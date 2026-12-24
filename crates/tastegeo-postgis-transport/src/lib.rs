#![doc = "Fail-closed `PostgreSQL` transport selection shared by `PostGIS` adapters."]
#![forbid(unsafe_code)]

use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use std::{io::Read as _, path::Path};

use rustls::pki_types::{CertificateDer, pem::PemObject as _};
use rustls::{ClientConfig, RootCertStore};
use tokio_postgres::config::SslMode;
use tokio_postgres::error::SqlState;
use tokio_postgres::{CancelToken, Client, Config, NoTls};
use tokio_postgres_rustls::MakeRustlsConnect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportPolicy {
    VerifiedTls,
    ExplicitCleartext,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportError {
    /// The configuration or the credentials are wrong; trying again does not help.
    Refused,
    /// The database is away for now (stopped, restarting, unreachable, or full).
    Unavailable,
}

/// Whether `error` means the database is away, rather than that it rejected the statement.
#[must_use]
pub fn is_outage(error: &tokio_postgres::Error) -> bool {
    match error.code() {
        Some(code) => is_outage_code(code),
        None => {
            error.is_closed()
                || std::error::Error::source(error)
                    .is_some_and(<dyn std::error::Error>::is::<std::io::Error>)
        }
    }
}

fn is_outage_code(code: &SqlState) -> bool {
    // Class 08 holds the connection exceptions.
    code.code().starts_with("08")
        || [
            SqlState::ADMIN_SHUTDOWN,
            SqlState::CRASH_SHUTDOWN,
            SqlState::CANNOT_CONNECT_NOW,
            SqlState::TOO_MANY_CONNECTIONS,
        ]
        .contains(code)
}

const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const CANCEL_TIMEOUT: Duration = Duration::from_secs(5);
const BUSY_RETRY: Duration = Duration::from_millis(100);

fn connection_timeout(config: &Config) -> Duration {
    config
        .get_connect_timeout()
        .copied()
        .filter(|timeout| !timeout.is_zero())
        .unwrap_or(DEFAULT_CONNECT_TIMEOUT)
        .min(MAX_CONNECT_TIMEOUT)
}

/// Parses an explicit transport policy without retaining or disclosing the connection string.
///
/// `sslmode=require` selects certificate and hostname verified TLS. `sslmode=disable` selects
/// cleartext only when the operator explicitly requested it. Modes capable of downgrade are
/// rejected.
///
/// # Errors
/// Returns a non-disclosing error for invalid configuration or a downgrade-capable SSL mode.
pub fn policy(connection_url: &str) -> Result<TransportPolicy, TransportError> {
    let config = Config::from_str(connection_url).map_err(|_| TransportError::Refused)?;
    match config.get_ssl_mode() {
        SslMode::Require => Ok(TransportPolicy::VerifiedTls),
        SslMode::Disable => Ok(TransportPolicy::ExplicitCleartext),
        _ => Err(TransportError::Refused),
    }
}

/// Connects using the explicit, non-downgradable policy encoded in the `PostgreSQL` configuration.
///
/// # Errors
/// Returns a non-disclosing error for configuration, trust-store, handshake, or connection failure.
pub async fn connect(connection_url: &str) -> Result<(Client, TransportPolicy), TransportError> {
    let selected = policy(connection_url)?;
    connect_with_policy(connection_url, selected).await
}

/// Connects with a policy supplied by a trusted caller such as an isolated integration harness.
/// Production adapters should use [`connect`] so deployment configuration remains fail-closed.
///
/// # Errors
/// Returns a non-disclosing error for invalid configuration, trust, or connection failure.
/// The complete DNS/TCP/TLS/authentication attempt has one deadline: 10 seconds by default,
/// honoring a positive `connect_timeout` up to the 30-second resource ceiling.
pub async fn connect_with_policy(
    connection_url: &str,
    selected: TransportPolicy,
) -> Result<(Client, TransportPolicy), TransportError> {
    let mut config = Config::from_str(connection_url).map_err(|_| TransportError::Refused)?;
    config.ssl_mode(match selected {
        TransportPolicy::VerifiedTls => SslMode::Require,
        TransportPolicy::ExplicitCleartext => SslMode::Disable,
    });
    let timeout = connection_timeout(&config);
    let client = tokio::time::timeout(timeout, connect_when_free(&config, selected))
        .await
        .map_err(|_| TransportError::Unavailable)??;
    Ok((client, selected))
}

/// A database whose connections are all taken answers again as soon as another reader ends.
async fn connect_when_free(
    config: &Config,
    selected: TransportPolicy,
) -> Result<Client, TransportError> {
    loop {
        match connect_once(config, selected).await? {
            Ok(client) => return Ok(client),
            Err(error) if error.code() == Some(&SqlState::TOO_MANY_CONNECTIONS) => {
                tokio::time::sleep(BUSY_RETRY).await;
            }
            Err(error) if error.code().is_none_or(is_outage_code) => {
                return Err(TransportError::Unavailable);
            }
            Err(_) => return Err(TransportError::Refused),
        }
    }
}

async fn connect_once(
    config: &Config,
    selected: TransportPolicy,
) -> Result<Result<Client, tokio_postgres::Error>, TransportError> {
    Ok(match selected {
        TransportPolicy::VerifiedTls => {
            config
                .connect(tls_connector()?)
                .await
                .map(|(client, connection)| {
                    tokio::spawn(async move {
                        let _ = connection.await;
                    });
                    client
                })
        }
        TransportPolicy::ExplicitCleartext => {
            config.connect(NoTls).await.map(|(client, connection)| {
                tokio::spawn(async move {
                    let _ = connection.await;
                });
                client
            })
        }
    })
}

/// Cancels a query over the same verified or explicitly clear transport class.
pub async fn cancel(token: CancelToken, selected: TransportPolicy) -> bool {
    tokio::time::timeout(CANCEL_TIMEOUT, async {
        match selected {
            TransportPolicy::VerifiedTls => match tls_connector() {
                Ok(connector) => token.cancel_query(connector).await.is_ok(),
                Err(_) => false,
            },
            TransportPolicy::ExplicitCleartext => token.cancel_query(NoTls).await.is_ok(),
        }
    })
    .await
    .unwrap_or(false)
}

fn tls_connector() -> Result<MakeRustlsConnect, TransportError> {
    let native = rustls_native_certs::load_native_certs();
    let mut roots = RootCertStore::empty();
    roots.add_parsable_certificates(native.certs);
    // An optional process-local CA bundle avoids changing the operating system trust store.
    // Reload on every new connection/cancel so a staged certificate rotation can keep both CAs.
    if let Some(path) = std::env::var_os("TASTEGEO_POSTGIS_ROOT_CA") {
        add_root_file(&mut roots, Path::new(&path))?;
    }
    if roots.is_empty() {
        return Err(TransportError::Refused);
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| TransportError::Refused)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(MakeRustlsConnect::new(config))
}

fn add_root_file(roots: &mut RootCertStore, path: &Path) -> Result<(), TransportError> {
    const MAX_BYTES: usize = 1_048_576;
    let name = path.as_os_str().to_string_lossy();
    if !path.is_absolute() || name.starts_with("\\\\") || name.starts_with("//") {
        return Err(TransportError::Refused);
    }
    if !std::fs::metadata(path)
        .map_err(|_| TransportError::Refused)?
        .is_file()
    {
        return Err(TransportError::Refused);
    }
    let file = std::fs::File::open(path).map_err(|_| TransportError::Refused)?;
    if !file
        .metadata()
        .map_err(|_| TransportError::Refused)?
        .is_file()
    {
        return Err(TransportError::Refused);
    }
    let mut bytes = Vec::new();
    file.take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| TransportError::Refused)?;
    if bytes.len() > MAX_BYTES {
        return Err(TransportError::Refused);
    }
    let mut count = 0;
    for cert in CertificateDer::pem_slice_iter(&bytes) {
        roots
            .add(cert.map_err(|_| TransportError::Refused)?)
            .map_err(|_| TransportError::Refused)?;
        count += 1;
    }
    if count == 0 {
        return Err(TransportError::Refused);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_database_that_is_away_is_told_from_a_wrong_configuration() {
        for code in ["08006", "08P01", "57P01", "57P02", "57P03", "53300"] {
            assert!(is_outage_code(&SqlState::from_code(code)), "{code}");
        }
        // A cancelled statement, a missing table, a wrong password, a full disk.
        for code in ["57014", "42P01", "28P01", "53100"] {
            assert!(!is_outage_code(&SqlState::from_code(code)), "{code}");
        }
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = free.local_addr().unwrap().port();
        drop(free);
        let url = format!("host=127.0.0.1 port={port} user=geo dbname=geo sslmode=");
        assert_eq!(
            connect(&format!("{url}disable")).await.err(),
            Some(TransportError::Unavailable)
        );
        assert_eq!(
            connect(&format!("{url}prefer")).await.err(),
            Some(TransportError::Refused)
        );
    }

    #[test]
    fn explicit_ca_file_is_local_bounded_and_not_silently_ignored() {
        for path in [
            "relative.pem",
            "\\\\server\\share\\root.pem",
            "//server/share/root.pem",
        ] {
            assert!(add_root_file(&mut RootCertStore::empty(), Path::new(path)).is_err());
        }
        let path = std::env::temp_dir().join(format!(
            "tastegeo-ca-{}-{}.pem",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::File::create_new(&path).unwrap();
        assert!(add_root_file(&mut RootCertStore::empty(), &path).is_err());
        std::fs::write(&path, b"not a CA bundle").unwrap();
        assert!(add_root_file(&mut RootCertStore::empty(), &path).is_err());
        std::fs::write(&path, vec![b'X'; 1_048_577]).unwrap();
        assert!(add_root_file(&mut RootCertStore::empty(), &path).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn whole_connection_deadline_is_finite_and_preserves_shorter_limits() {
        for (suffix, seconds) in [
            ("", 10),
            ("connect_timeout=0", 10),
            ("connect_timeout=1", 1),
            ("connect_timeout=120", 30),
        ] {
            let config = Config::from_str(&format!("host=localhost {suffix}")).unwrap();
            assert_eq!(connection_timeout(&config), Duration::from_secs(seconds));
        }
    }

    #[tokio::test]
    async fn required_tls_does_not_fall_back_to_plaintext() {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let peer = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0; 8];
            stream.read_exact(&mut request).await.unwrap();
            assert_eq!(request, [0, 0, 0, 8, 4, 210, 22, 47]);
            stream.write_all(b"N").await.unwrap();
            let mut next = [0; 1];
            stream.read(&mut next).await.unwrap()
        });
        let url = format!(
            "host=127.0.0.1 port={} user=fixture sslmode=require connect_timeout=1",
            address.port()
        );
        assert!(connect(&url).await.is_err());
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(2), peer)
                .await
                .unwrap()
                .unwrap(),
            0,
            "required TLS must not send a plaintext startup/password"
        );
    }

    #[tokio::test]
    async fn connection_timeout_covers_silent_tls_peer() {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let peer = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0; 8];
            stream.read_exact(&mut request).await.unwrap();
            stream.write_all(b"S").await.unwrap();
            std::future::pending::<()>().await;
        });
        let url = format!(
            "host=127.0.0.1 port={} user=fixture sslmode=require connect_timeout=1",
            address.port()
        );
        let outcome = tokio::time::timeout(Duration::from_millis(1800), connect(&url)).await;
        peer.abort();
        assert!(
            matches!(outcome, Ok(Err(_))),
            "the deadline must include the TLS handshake"
        );
    }

    #[tokio::test]
    async fn connection_timeout_covers_silent_authentication_peer() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let peer = tokio::spawn(async move {
            let (_stream, _) = listener.accept().await.unwrap();
            std::future::pending::<()>().await;
        });
        let url = format!(
            "host=127.0.0.1 port={} user=fixture dbname=fixture sslmode=disable connect_timeout=1",
            address.port()
        );
        let outcome =
            tokio::time::timeout(std::time::Duration::from_millis(1800), connect(&url)).await;
        peer.abort();
        assert!(
            matches!(outcome, Ok(Err(_))),
            "the connect limit must include authentication, not only TCP establishment"
        );
    }

    #[test]
    fn requires_explicit_non_downgradable_ssl_mode() {
        assert_eq!(
            policy("host=localhost sslmode=require").unwrap(),
            TransportPolicy::VerifiedTls
        );
        assert_eq!(
            policy("host=localhost sslmode=disable").unwrap(),
            TransportPolicy::ExplicitCleartext
        );
        assert!(policy("host=localhost sslmode=prefer").is_err());
        assert!(policy("host=localhost").is_err());
    }
}
