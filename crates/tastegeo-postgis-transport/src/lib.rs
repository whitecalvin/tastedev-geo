#![doc = "Fail-closed `PostgreSQL` transport selection shared by `PostGIS` adapters."]
#![forbid(unsafe_code)]

use std::str::FromStr;
use std::sync::Arc;

use rustls::{ClientConfig, RootCertStore};
use tokio_postgres::config::SslMode;
use tokio_postgres::{CancelToken, Client, Config, NoTls};
use tokio_postgres_rustls::MakeRustlsConnect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportPolicy {
    VerifiedTls,
    ExplicitCleartext,
}

#[derive(Debug)]
pub struct TransportError;

/// Parses an explicit transport policy without retaining or disclosing the connection string.
///
/// `sslmode=require` selects certificate and hostname verified TLS. `sslmode=disable` selects
/// cleartext only when the operator explicitly requested it. Modes capable of downgrade are
/// rejected.
///
/// # Errors
/// Returns a non-disclosing error for invalid configuration or a downgrade-capable SSL mode.
pub fn policy(connection_url: &str) -> Result<TransportPolicy, TransportError> {
    let config = Config::from_str(connection_url).map_err(|_| TransportError)?;
    match config.get_ssl_mode() {
        SslMode::Require => Ok(TransportPolicy::VerifiedTls),
        SslMode::Disable => Ok(TransportPolicy::ExplicitCleartext),
        _ => Err(TransportError),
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
pub async fn connect_with_policy(
    connection_url: &str,
    selected: TransportPolicy,
) -> Result<(Client, TransportPolicy), TransportError> {
    let mut config = Config::from_str(connection_url).map_err(|_| TransportError)?;
    config.ssl_mode(match selected {
        TransportPolicy::VerifiedTls => SslMode::Require,
        TransportPolicy::ExplicitCleartext => SslMode::Disable,
    });
    let client = match selected {
        TransportPolicy::VerifiedTls => {
            let (client, connection) = config
                .connect(tls_connector()?)
                .await
                .map_err(|_| TransportError)?;
            tokio::spawn(async move {
                let _ = connection.await;
            });
            client
        }
        TransportPolicy::ExplicitCleartext => {
            let (client, connection) = config.connect(NoTls).await.map_err(|_| TransportError)?;
            tokio::spawn(async move {
                let _ = connection.await;
            });
            client
        }
    };
    Ok((client, selected))
}

/// Cancels a query over the same verified or explicitly clear transport class.
pub async fn cancel(token: CancelToken, selected: TransportPolicy) -> bool {
    match selected {
        TransportPolicy::VerifiedTls => match tls_connector() {
            Ok(connector) => token.cancel_query(connector).await.is_ok(),
            Err(_) => false,
        },
        TransportPolicy::ExplicitCleartext => token.cancel_query(NoTls).await.is_ok(),
    }
}

fn tls_connector() -> Result<MakeRustlsConnect, TransportError> {
    let native = rustls_native_certs::load_native_certs();
    let mut roots = RootCertStore::empty();
    let (accepted, _) = roots.add_parsable_certificates(native.certs);
    if accepted == 0 {
        return Err(TransportError);
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| TransportError)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(MakeRustlsConnect::new(config))
}

#[cfg(test)]
mod tests {
    use super::*;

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
