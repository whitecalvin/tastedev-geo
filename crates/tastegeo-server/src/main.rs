#![forbid(unsafe_code)]

mod native_config;

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tastegeo_lock_postgis::{LockTableNames, PostgisFeatureLockBackend};

use tastegeo_server::{
    AppState, CatalogRebuilder, DataDirReloadTrigger, DurableRestStateStore, OwsBootstrap,
    OwsBootstrapLimits, ReloadableOwsHandler, RequestLimits, SEED_JOURNAL_FILE,
    anonymous_read_security, bearer_read_admin_security_from_environment,
    bearer_read_security_from_environment, bootstrap_ows_from_catalog_with_runtime_backends,
    bootstrap_ows_from_data_dir_with_runtime_backends, local_basic_security, resume_seeds, router,
    serve, watch_data_dir_changes,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use native_config::{NativeConfigSource, NativeRuntimeConfig};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StartupMode {
    Serve,
    HealthCheck,
}

#[derive(Clone, Default)]
struct NativeRuntimeBackends {
    feature_locks: Option<Arc<dyn tastegeo_wfs::FeatureLockBackend>>,
    feature_versions: Option<Arc<tastegeo_wfs::FeatureVersionManager>>,
    tile_cache: Option<Arc<tastegeo_tile_cache::FileTileCache>>,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let native_source = NativeConfigSource::from_process()?;
    if startup_mode()? == StartupMode::HealthCheck {
        return readiness_probe(probe_address(parse_listener_address(
            native_source.listener_address(),
        )?))
        .await;
    }
    if cfg!(target_os = "macos")
        && !native_source.is_configured()
        && let Some((node, script)) = macos_app_start(&std::env::current_exe()?.canonicalize()?)
    {
        let status = std::process::Command::new(node)
            .arg(script)
            .arg(std::env::current_exe()?)
            .status()?;
        return if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other("TASTEGEO did not start"))
        };
    }
    run_server(native_source.resolve()?).await
}

/// 설정 없이 연 macOS 앱(`TASTEGEO.app`)의 동봉 Node.js 와 시작 스크립트. 그 스크립트가 첫 설정을 만들고 이 서버를 다시 부른다.
fn macos_app_start(executable: &Path) -> Option<(PathBuf, PathBuf)> {
    let resources = executable.parent()?.parent()?.join("Resources");
    let node = resources.join("node/bin/node");
    let script = resources.join("admin/scripts/start-macos.mjs");
    (node.is_file() && script.is_file()).then_some((node, script))
}

#[allow(clippy::too_many_lines)]
async fn run_server(native: NativeRuntimeConfig) -> std::io::Result<()> {
    let data_dir = native.data_dir;
    let online_resource = native
        .online_resource
        .unwrap_or_else(|| "http://127.0.0.1:8081/ows".to_owned());
    // WPS 의 GetCapabilities 에 쓰는 주소 — 공개 OWS 주소(…/ows) 옆의 …/wps.
    let wps_online_resource = format!(
        "{}/wps",
        online_resource
            .strip_suffix("/ows")
            .unwrap_or(online_resource.trim_end_matches('/'))
    );
    // 클러스터 설정 맞추기 — 여러 서버가 공유 디스크의 상태 파일 하나를 보고, 다른 서버가 쓴 새 판을 받는다.
    let cluster_interval = cluster_sync_interval()?;
    let mut bootstrap_limits = ows_bootstrap_limits_from_environment()?;
    // 파일(GeoPackage · Shapefile)은 여러 서버가 함께 편집할 수 없다.
    bootstrap_limits.read_only_files = cluster_interval.is_some();
    let backends = native_runtime_backends(
        &data_dir,
        native.tile_cache_dir.as_deref(),
        &bootstrap_limits,
    )
    .await?;
    let imported = bootstrap_ows_from_data_dir_with_runtime_backends(
        &data_dir,
        online_resource.clone(),
        8 * 1024 * 1024,
        &bootstrap_limits,
        backends.feature_locks.clone(),
        backends.feature_versions.clone(),
        backends.tile_cache.clone(),
    )
    .await
    .map_err(|error| std::io::Error::other(format!("OWS bootstrap failed: {error}")))?;
    let (bootstrap, durable_store, layer_rules, directory) = recover_durable_runtime(
        &data_dir,
        native.state_path,
        imported,
        online_resource.clone(),
        &bootstrap_limits,
        &backends,
    )
    .await?;
    let durable_mode = durable_store.is_some();
    if cluster_interval.is_some() && !durable_mode {
        return Err(std::io::Error::other(
            "TASTEGEO_CLUSTER_SYNC_SECONDS needs a runtime state path (GEOSERVER_RS_STATE_PATH or state_path) on a shared disk",
        ));
    }
    let cluster_wake = Arc::new(tokio::sync::Notify::new());
    let durable_store = durable_store.map(|store| store.with_stale_signal(cluster_wake.clone()));
    let unreadable = bootstrap.unreadable_resources;
    let mut reloadable =
        ReloadableOwsHandler::new_with_catalog(bootstrap.handler, bootstrap.configured)
            .with_layer_rules(layer_rules)
            .with_security_directory(directory);
    if let Some(store) = durable_store {
        reloadable = reloadable.with_durable_store(store);
    }
    let reloadable = std::sync::Arc::new(reloadable);
    let security_directory = reloadable.security_directory_handle();
    let catalog_rebuilder =
        catalog_rebuilder(online_resource.clone(), &bootstrap_limits, &backends);
    // 관리 콘솔의 로그 보기(/admin/logs)가 읽는 최근 로그. 경고 · 오류는 표준 오류로도 내보내 서비스 관리자 기록에 남긴다.
    let log = Arc::new(tastegeo_observability::RingLog::new(
        log_buffer_lines()?,
        true,
    ));
    if !unreadable.is_empty() {
        log.server(
            tastegeo_observability::LogLevel::Warn,
            format!(
                "layers left out, their tables are missing or cannot be read (checked again every minute): {}",
                unreadable.into_iter().collect::<Vec<_>>().join(", ")
            ),
        );
    }
    let mut state = AppState::new(RequestLimits {
        max_upload_bytes: max_upload_bytes()?,
        ..RequestLimits::default()
    })
    .with_log_buffer(log.clone())
    .with_tile_cache_metrics(backends.tile_cache.clone())
    .with_ows_handler(reloadable.clone())
    .with_rest_catalog(reloadable.clone())
    .with_catalog_rebuilder(catalog_rebuilder)
    .with_data_dir_root(&data_dir)?;
    // 타일 미리 만들기 작업 일지 — 캐시 폴더에 두고, 지난 실행에서 끝나지 않은 작업을 시작할 때 다시 줄 세운다.
    if let Some(cache_dir) = native.tile_cache_dir.as_deref()
        && backends.tile_cache.is_some()
    {
        state = state.with_seed_journal(cache_dir.join(SEED_JOURNAL_FILE));
    }
    let reload_trigger = (!durable_mode).then(|| {
        let mut trigger = DataDirReloadTrigger::new(
            reloadable,
            data_dir.clone(),
            online_resource,
            8 * 1024 * 1024,
            bootstrap_limits,
        );
        if let Some(feature_locks) = backends.feature_locks.clone() {
            trigger = trigger.with_feature_lock_backend(feature_locks);
        }
        if let Some(feature_versions) = backends.feature_versions.clone() {
            trigger = trigger.with_feature_version_manager(feature_versions);
        }
        if let Some(tile_cache) = backends.tile_cache.clone() {
            trigger = trigger.with_tile_cache(tile_cache);
        }
        Arc::new(trigger)
    });
    if let Some(trigger) = &reload_trigger {
        state = state.with_reload_trigger(trigger.clone());
    }
    // 관리 콘솔의 마이그레이션 보고 — 이 폴더 바로 아래에 복사해 둔 GeoServer data_dir 만 분석한다.
    if let Some(root) =
        optional_environment("TASTEGEO_MIGRATION_ROOT")?.filter(|root| !root.trim().is_empty())
    {
        state = state.with_migration_root(PathBuf::from(root.trim()));
    }
    // 설치본의 GeoServer 샘플(읽기 전용) — 관리 콘솔의 「샘플 넣기」(/admin/samples)가 쓰는 곳. 없으면 그 기능만 꺼진다.
    if let Some(root) =
        optional_environment("TASTEGEO_SAMPLE_DATA_DIR")?.filter(|root| !root.trim().is_empty())
    {
        match state.clone().with_sample_data_root(Path::new(root.trim())) {
            Ok(next) => state = next,
            Err(_) => {
                eprintln!("TASTEGEO_SAMPLE_DATA_DIR is not a directory; sample install is off");
            }
        }
    }
    state = state.with_wps_online_resource(wps_online_resource);
    state = configure_security(state)?;
    // 관리 디렉터리의 사용자 · 그룹 · 역할(REST /rest/security/usergroup · roles) — Basic 으로 로그인하고 역할을 받는다.
    state = state.with_security_directory(security_directory);
    if let Some(networks) = trusted_proxies()? {
        state =
            state.with_client_ip_policy(tastegeo_server::ClientIpPolicy::TrustedProxies(networks));
    }
    let listen = parse_listener_address(native.listen_address.as_deref())?;
    if let Some(interval) = cluster_interval {
        state = state.with_cluster_sync(
            cluster_node_name(listen.port())?,
            listen.to_string(),
            interval,
            cluster_wake.clone(),
        );
    }
    let shutdown_delay = shutdown_delay(cluster_interval.is_some())?;
    let stop_on_stdin_close = explicit_boolean_environment("TASTEGEO_STOP_ON_STDIN_CLOSE")?;
    state.set_ready(true);
    // SSO(JWT) 제공자의 공개 키 — 지금 받고 10분마다 다시 받는다(설정이 없으면 아무것도 하지 않는다).
    tokio::spawn(tastegeo_server::refresh_jwt_keys_periodically(
        state.clone(),
    ));
    // 이어 한 수 · 건너뛴 수는 서버 로그에 남는다.
    let _ = resume_seeds(&state);
    let listener = TcpListener::bind(listen).await?;
    let watch_enabled = native.watch_data_dir;
    if watch_enabled && durable_mode {
        return Err(std::io::Error::other(
            "data directory watch conflicts with durable runtime state",
        ));
    }
    let (shutdown_sender, shutdown_receiver) = tokio::sync::watch::channel(false);
    let cluster_task = cluster_interval.map(|_| {
        tokio::spawn(tastegeo_server::run_cluster_sync(
            state.clone(),
            shutdown_receiver.clone(),
        ))
    });
    let recovery_task = tokio::spawn(tastegeo_server::recover_unavailable_stores(
        state.clone(),
        shutdown_receiver.clone(),
    ));
    let watcher = watch_enabled.then(|| {
        let trigger = reload_trigger.expect("watch requires a source reload trigger");
        tokio::spawn(watch_data_dir_changes(
            data_dir,
            trigger,
            std::time::Duration::from_secs(2),
            std::time::Duration::from_secs(2),
            shutdown_receiver,
        ))
    });
    log.server(
        tastegeo_observability::LogLevel::Info,
        format!(
            "TASTEGEO {} listening on {}",
            env!("CARGO_PKG_VERSION"),
            listener
                .local_addr()
                .map_or_else(|_| "?".to_owned(), |address| address.to_string())
        ),
    );
    let (stopping, leaving) = (log.clone(), state.clone());
    let result = serve(listener, router(state.clone()), async move {
        tokio::select! {
            () = shutdown_signal() => {}
            () = stdin_closed(), if stop_on_stdin_close => {}
        }
        stopping.server(tastegeo_observability::LogLevel::Info, "shutdown requested");
        // 부하 분산기가 이 서버를 빼는 동안에는 요청을 계속 받는다.
        leaving.set_ready(false);
        cluster_wake.notify_one();
        tokio::time::sleep(shutdown_delay).await;
    })
    .await;
    let _ = shutdown_sender.send(true);
    if let Err(error) = &result {
        log.server(
            tastegeo_observability::LogLevel::Error,
            format!("server stopped: {error}"),
        );
    }
    recovery_task.abort();
    if let Some(task) = cluster_task {
        let _ = task.await;
        tastegeo_server::leave_cluster(state).await;
    }
    if let Some(watcher) = watcher {
        watcher
            .await
            .map_err(|_| std::io::Error::other("watch task failed"))?
            .map_err(|_| std::io::Error::other("watch task failed"))?;
    }
    result
}

/// How often a cluster server checks the shared state file — `TASTEGEO_CLUSTER_SYNC_SECONDS`,
/// 1 to 3 600; unset or 0 keeps cluster sync off.
fn cluster_sync_interval() -> std::io::Result<Option<Duration>> {
    match optional_environment("TASTEGEO_CLUSTER_SYNC_SECONDS")? {
        None => Ok(None),
        Some(value) => match value.trim().parse::<u64>() {
            Ok(0) => Ok(None),
            Ok(seconds) if seconds <= 3_600 => Ok(Some(Duration::from_secs(seconds))),
            _ => Err(std::io::Error::other(
                "TASTEGEO_CLUSTER_SYNC_SECONDS must be between 0 and 3600",
            )),
        },
    }
}

/// Networks whose `Forwarded` and `X-Forwarded-For` headers name the caller —
/// `TASTEGEO_TRUSTED_PROXIES`, addresses or CIDR networks separated by commas.
fn trusted_proxies() -> std::io::Result<Option<Vec<ipnet::IpNet>>> {
    let Some(value) = optional_environment("TASTEGEO_TRUSTED_PROXIES")? else {
        return Ok(None);
    };
    let networks = parse_trusted_proxies(&value)?;
    Ok((!networks.is_empty()).then_some(networks))
}

fn parse_trusted_proxies(value: &str) -> std::io::Result<Vec<ipnet::IpNet>> {
    value
        .split(',')
        .map(str::trim)
        .filter(|network| !network.is_empty())
        .map(|network| {
            network
                .parse::<ipnet::IpNet>()
                .or_else(|_| network.parse::<IpAddr>().map(ipnet::IpNet::from))
                .map_err(|_| {
                    std::io::Error::other(
                        "TASTEGEO_TRUSTED_PROXIES must be addresses or networks (10.0.0.0/8) separated by commas",
                    )
                })
        })
        .collect()
}

/// How long a stopping server answers `/health/ready` with 503 and still takes requests —
/// `TASTEGEO_SHUTDOWN_DELAY_SECONDS`, 0 to 60; 5 in a cluster and 0 otherwise.
fn shutdown_delay(cluster: bool) -> std::io::Result<Duration> {
    let seconds = match optional_environment("TASTEGEO_SHUTDOWN_DELAY_SECONDS")? {
        None => u64::from(cluster) * 5,
        Some(value) => value
            .trim()
            .parse::<u64>()
            .ok()
            .filter(|seconds| *seconds <= 60)
            .ok_or_else(|| {
                std::io::Error::other("TASTEGEO_SHUTDOWN_DELAY_SECONDS must be between 0 and 60")
            })?,
    };
    Ok(Duration::from_secs(seconds))
}

/// Resolves when the program that started this server closes its standard input: how the Windows
/// service host asks it to stop (`TASTEGEO_STOP_ON_STDIN_CLOSE`).
async fn stdin_closed() {
    let (closed, wait) = tokio::sync::oneshot::channel::<()>();
    // A thread of its own: a blocking task would keep the runtime from ending.
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
        drop(closed);
    });
    let _ = wait.await;
}

/// This server's name in `/admin/cluster` — `TASTEGEO_NODE_NAME`, else the host name and the port,
/// as several servers may run on one host.
fn cluster_node_name(port: u16) -> std::io::Result<String> {
    if let Some(name) =
        optional_environment("TASTEGEO_NODE_NAME")?.filter(|name| !name.trim().is_empty())
    {
        return Ok(name.trim().chars().take(64).collect());
    }
    let host = std::env::var("COMPUTERNAME")
        .ok()
        .or_else(|| std::env::var("HOSTNAME").ok())
        .or_else(|| {
            std::fs::read_to_string("/etc/hostname")
                .ok()
                .map(|name| name.trim().to_owned())
        })
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "tastegeo".to_owned());
    let host = host.trim().chars().take(58).collect::<String>();
    Ok(format!("{host}-{port}"))
}

/// Lines kept for `/admin/logs` — `TASTEGEO_LOG_BUFFER_LINES`, 100 to 100 000, default 5 000.
/// Largest data file a REST upload takes (`TASTEGEO_MAX_UPLOAD_MB`, 4 096 by default).
fn max_upload_bytes() -> std::io::Result<usize> {
    match optional_environment("TASTEGEO_MAX_UPLOAD_MB")? {
        None => Ok(4096 * 1024 * 1024),
        Some(value) => value
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|megabytes| (1..=16_384).contains(megabytes))
            .map(|megabytes| megabytes * 1024 * 1024)
            .ok_or_else(|| {
                std::io::Error::other("TASTEGEO_MAX_UPLOAD_MB must be between 1 and 16384")
            }),
    }
}

fn log_buffer_lines() -> std::io::Result<usize> {
    match optional_environment("TASTEGEO_LOG_BUFFER_LINES")? {
        None => Ok(5_000),
        Some(value) => value
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|lines| (100..=100_000).contains(lines))
            .ok_or_else(|| {
                std::io::Error::other("TASTEGEO_LOG_BUFFER_LINES must be between 100 and 100000")
            }),
    }
}

async fn native_runtime_backends(
    data_dir: &Path,
    tile_cache_dir: Option<&Path>,
    limits: &OwsBootstrapLimits,
) -> std::io::Result<NativeRuntimeBackends> {
    Ok(NativeRuntimeBackends {
        feature_locks: durable_feature_locks(limits).await?,
        feature_versions: durable_feature_versions(data_dir, limits)?,
        tile_cache: file_tile_cache(data_dir, tile_cache_dir)?,
    })
}

fn catalog_rebuilder(
    online_resource: String,
    limits: &OwsBootstrapLimits,
    backends: &NativeRuntimeBackends,
) -> Arc<CatalogRebuilder> {
    let mut rebuilder = CatalogRebuilder::new(online_resource, *limits);
    if let Some(backend) = &backends.feature_locks {
        rebuilder = rebuilder.with_feature_lock_backend(backend.clone());
    }
    if let Some(manager) = &backends.feature_versions {
        rebuilder = rebuilder.with_feature_version_manager(manager.clone());
    }
    if let Some(cache) = &backends.tile_cache {
        rebuilder = rebuilder.with_tile_cache(cache.clone());
    }
    Arc::new(rebuilder)
}

fn configure_security(mut state: AppState) -> std::io::Result<AppState> {
    let anonymous_read = explicit_boolean_environment("GEOSERVER_RS_ALLOW_ANONYMOUS_READ")?;
    let bearer_configured = std::env::var_os("GEOSERVER_RS_BEARER_TOKEN").is_some();
    let admin_bearer_configured = std::env::var_os("GEOSERVER_RS_ADMIN_BEARER_TOKEN").is_some();
    let basic_variables = [
        "GEOSERVER_RS_BASIC_USER",
        "GEOSERVER_RS_BASIC_PASSWORD_HASH",
        "GEOSERVER_RS_BASIC_ROLES",
    ];
    let basic_count = basic_variables
        .iter()
        .filter(|name| std::env::var_os(name).is_some())
        .count();
    let basic_configured = basic_count > 0;
    if basic_count != 0 && basic_count != basic_variables.len() {
        return Err(std::io::Error::other("incomplete security configuration"));
    }
    if (anonymous_read && (bearer_configured || admin_bearer_configured || basic_configured))
        || (basic_configured && (bearer_configured || admin_bearer_configured))
    {
        return Err(std::io::Error::other("conflicting security configuration"));
    }
    if anonymous_read {
        let (authenticator, policy) = anonymous_read_security();
        state = state.with_security(authenticator, policy);
    } else if basic_configured {
        let subject = std::env::var("GEOSERVER_RS_BASIC_USER")
            .map_err(|_| std::io::Error::other("security bootstrap failed"))?;
        let roles = parse_local_roles(
            &std::env::var("GEOSERVER_RS_BASIC_ROLES")
                .map_err(|_| std::io::Error::other("security bootstrap failed"))?,
        )?;
        let reference =
            tastegeo_catalog::SecretReference::environment("GEOSERVER_RS_BASIC_PASSWORD_HASH")
                .map_err(|_| std::io::Error::other("security bootstrap failed"))?;
        let password_hash =
            tastegeo_security::SecretResolver::new(tastegeo_security::ProcessEnvironment)
                .resolve(&reference)
                .map_err(|_| std::io::Error::other("security bootstrap failed"))?;
        let (authenticator, policy) = local_basic_security(subject, &password_hash, &roles)
            .map_err(|_| std::io::Error::other("security bootstrap failed"))?;
        state = state.with_security(authenticator, policy);
    } else if admin_bearer_configured {
        let (authenticator, policy) = bearer_read_admin_security_from_environment(
            "GEOSERVER_RS_BEARER_TOKEN",
            "GEOSERVER_RS_ADMIN_BEARER_TOKEN",
        )
        .map_err(|_| std::io::Error::other("security bootstrap failed"))?;
        state = state.with_security(authenticator, policy);
    } else if bearer_configured {
        let (authenticator, policy) =
            bearer_read_security_from_environment("GEOSERVER_RS_BEARER_TOKEN")
                .map_err(|_| std::io::Error::other("security bootstrap failed"))?;
        state = state.with_security(authenticator, policy);
    }
    Ok(state)
}

fn parse_local_roles(value: &str) -> std::io::Result<BTreeSet<String>> {
    let values = value.split(',').collect::<Vec<_>>();
    let roles = values
        .iter()
        .copied()
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    if values.is_empty()
        || values.len() != roles.len()
        || roles
            .iter()
            .any(|role| !matches!(role.as_str(), "reader" | "administrator"))
    {
        return Err(std::io::Error::other("security bootstrap failed"));
    }
    Ok(roles)
}

async fn recover_durable_runtime(
    data_dir: &Path,
    state_path: Option<std::ffi::OsString>,
    imported: OwsBootstrap,
    online_resource: String,
    limits: &OwsBootstrapLimits,
    backends: &NativeRuntimeBackends,
) -> std::io::Result<(
    OwsBootstrap,
    Option<DurableRestStateStore>,
    tastegeo_security::LayerRules,
    tastegeo_security::SecurityDirectory,
)> {
    let Some(path) = state_path else {
        return Ok((
            imported,
            None,
            tastegeo_security::LayerRules::default(),
            tastegeo_security::SecurityDirectory::default(),
        ));
    };
    let store = DurableRestStateStore::new(path.into(), data_dir, 16 * 1024 * 1024)
        .map_err(|_| std::io::Error::other("runtime state path validation failed"))?;
    let recovery = store
        .load_recovering()
        .map_err(|_| std::io::Error::other("runtime state recovery failed"))?;
    let Some(state) = recovery.state else {
        return Ok((
            imported,
            Some(store),
            tastegeo_security::LayerRules::default(),
            tastegeo_security::SecurityDirectory::default(),
        ));
    };
    let layer_rules = tastegeo_security::LayerRules::from_map(&state.layer_rules)
        .map_err(|_| std::io::Error::other("runtime state layer rules are invalid"))?;
    let mut recovered = bootstrap_ows_from_catalog_with_runtime_backends(
        state.catalog.clone(),
        online_resource,
        limits,
        backends.feature_locks.clone(),
        backends.feature_versions.clone(),
        backends.tile_cache.clone(),
    )
    .await
    .map_err(|_| std::io::Error::other("runtime state catalog activation failed"))?;
    for (service, settings) in [
        (tastegeo_ogc_common::Service::Wms, &state.wms),
        (tastegeo_ogc_common::Service::Wfs, &state.wfs),
        (tastegeo_ogc_common::Service::Wmts, &state.wmts),
        (tastegeo_ogc_common::Service::Wcs, &state.wcs),
    ] {
        if let Some(settings) = settings {
            recovered
                .handler
                .update_service_settings(service, settings.clone())
                .map_err(|_| std::io::Error::other("runtime state activation failed"))?;
        }
    }
    recovered
        .handler
        .set_wfs_stored_queries(state.wfs_stored_queries.clone());
    if recovery.used_backup {
        store
            .save(&state)
            .map_err(|_| std::io::Error::other("runtime state repair failed"))?;
    }
    recovered.configured = state.catalog;
    Ok((recovered, Some(store), layer_rules, state.security))
}

fn file_tile_cache(
    data_dir: &Path,
    root: Option<&Path>,
) -> std::io::Result<Option<Arc<tastegeo_tile_cache::FileTileCache>>> {
    let Some(root) = root else {
        return Ok(None);
    };
    let root = validate_tile_cache_root(data_dir, root)?;
    let max_tile = optional_environment("GEOSERVER_RS_TILE_CACHE_MAX_TILE_BYTES")?;
    let max_total = optional_environment("GEOSERVER_RS_TILE_CACHE_MAX_TOTAL_BYTES")?;
    let (max_tile, max_total) = parse_tile_cache_limits(max_tile.as_deref(), max_total.as_deref())?;
    tastegeo_tile_cache::FileTileCache::open(root, max_tile, max_total)
        .map(Arc::new)
        .map(Some)
        .map_err(|_| std::io::Error::other("tile cache bootstrap failed"))
}

fn validate_native_data_dir(root: &Path) -> std::io::Result<PathBuf> {
    if !root.is_absolute() || !root.is_dir() {
        return Err(std::io::Error::other("data directory unavailable"));
    }
    root.canonicalize()
        .map_err(|_| std::io::Error::other("data directory unavailable"))
}

fn optional_environment(name: &str) -> std::io::Result<Option<String>> {
    match std::env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => {
            Err(std::io::Error::other("invalid environment configuration"))
        }
    }
}

fn ows_bootstrap_limits_from_environment() -> std::io::Result<OwsBootstrapLimits> {
    let mut limits = OwsBootstrapLimits::default();
    limits.wfs_202 = explicit_boolean_environment("GEOSERVER_RS_WFS_202")?;
    limits.max_scan_features = parse_feature_scan_limit(
        optional_environment("GEOSERVER_RS_MAX_SCAN_FEATURES")?.as_deref(),
        limits.max_features,
        limits.max_scan_features,
    )?;
    if let Some(value) = optional_environment("GEOSERVER_RS_MAX_MAP_FEATURES")? {
        limits.map_execution.max_features_per_layer = value
            .parse()
            .ok()
            .filter(|parsed| (1..=1_000_000).contains(parsed))
            .ok_or_else(|| std::io::Error::other("invalid map feature limit"))?;
    }
    Ok(limits)
}

fn parse_tile_cache_limits(
    max_tile: Option<&str>,
    max_total: Option<&str>,
) -> std::io::Result<(usize, u64)> {
    const DEFAULT_MAX_TILE: u64 = 4 * 1024 * 1024;
    const DEFAULT_MAX_TOTAL: u64 = 1024 * 1024 * 1024;
    const MAX_TILE: u64 = 64 * 1024 * 1024;
    const MAX_TOTAL: u64 = 1024 * 1024 * 1024 * 1024;
    let max_tile = parse_bounded_decimal(max_tile, DEFAULT_MAX_TILE, MAX_TILE)?;
    let max_total = parse_bounded_decimal(max_total, DEFAULT_MAX_TOTAL, MAX_TOTAL)?;
    if max_total < max_tile {
        return Err(std::io::Error::other("invalid tile cache limits"));
    }
    Ok((
        usize::try_from(max_tile)
            .map_err(|_| std::io::Error::other("invalid tile cache limits"))?,
        max_total,
    ))
}

fn parse_bounded_decimal(value: Option<&str>, default: u64, maximum: u64) -> std::io::Result<u64> {
    let Some(value) = value else {
        return Ok(default);
    };
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(std::io::Error::other("invalid tile cache limits"));
    }
    let parsed = value
        .parse::<u64>()
        .map_err(|_| std::io::Error::other("invalid tile cache limits"))?;
    if parsed == 0 || parsed > maximum {
        return Err(std::io::Error::other("invalid tile cache limits"));
    }
    Ok(parsed)
}

fn parse_feature_scan_limit(
    value: Option<&str>,
    max_features: u64,
    default: u64,
) -> std::io::Result<u64> {
    const MAX_SCAN_FEATURES: u64 = 100_000_000;
    let Some(value) = value else {
        return Ok(default);
    };
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(std::io::Error::other("invalid OWS feature scan limit"));
    }
    let parsed = value
        .parse::<u64>()
        .ok()
        .filter(|parsed| *parsed >= max_features && *parsed <= MAX_SCAN_FEATURES)
        .ok_or_else(|| std::io::Error::other("invalid OWS feature scan limit"))?;
    Ok(parsed)
}

fn validate_tile_cache_root(data_dir: &Path, root: &Path) -> std::io::Result<PathBuf> {
    if !root.is_absolute() || !root.is_dir() {
        return Err(std::io::Error::other("invalid tile cache directory"));
    }
    let data_dir = data_dir
        .canonicalize()
        .map_err(|_| std::io::Error::other("data directory unavailable"))?;
    let root = root
        .canonicalize()
        .map_err(|_| std::io::Error::other("tile cache directory unavailable"))?;
    if root.starts_with(&data_dir) {
        return Err(std::io::Error::other("invalid tile cache directory"));
    }
    Ok(root)
}

fn parse_listener_address(value: Option<&str>) -> std::io::Result<SocketAddr> {
    value
        .unwrap_or("127.0.0.1:8081")
        .parse()
        .map_err(|_| std::io::Error::other("invalid listen address"))
}

fn startup_mode() -> std::io::Result<StartupMode> {
    let mut arguments = std::env::args_os().skip(1);
    parse_startup_mode(arguments.next().as_deref(), arguments.next().is_some())
}

fn parse_startup_mode(first: Option<&OsStr>, has_extra: bool) -> std::io::Result<StartupMode> {
    match (first.and_then(OsStr::to_str), has_extra) {
        (None, false) if first.is_none() => Ok(StartupMode::Serve),
        (Some("--health-check"), false) => Ok(StartupMode::HealthCheck),
        _ => Err(std::io::Error::other("invalid startup arguments")),
    }
}

fn probe_address(listener: SocketAddr) -> SocketAddr {
    let loopback = match listener.ip() {
        IpAddr::V4(_) => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(_) => IpAddr::V6(Ipv6Addr::LOCALHOST),
    };
    SocketAddr::new(loopback, listener.port())
}

async fn readiness_probe(address: SocketAddr) -> std::io::Result<()> {
    tokio::time::timeout(Duration::from_secs(2), async move {
        let mut stream = tokio::net::TcpStream::connect(address)
            .await
            .map_err(|_| std::io::Error::other("readiness probe failed"))?;
        stream
            .write_all(
                b"GET /health/ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
            )
            .await
            .map_err(|_| std::io::Error::other("readiness probe failed"))?;
        let mut response = [0_u8; 1024];
        let mut used = 0;
        while used < response.len() {
            let read = stream
                .read(&mut response[used..])
                .await
                .map_err(|_| std::io::Error::other("readiness probe failed"))?;
            if read == 0 {
                break;
            }
            used += read;
            if response[..used].windows(2).any(|window| window == b"\r\n") {
                break;
            }
        }
        let first_line_end = response[..used]
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or_else(|| std::io::Error::other("readiness probe failed"))?;
        let first_line = &response[..first_line_end];
        if first_line != b"HTTP/1.1 200 OK" && first_line != b"HTTP/1.0 200 OK" {
            return Err(std::io::Error::other("readiness probe failed"));
        }
        Ok(())
    })
    .await
    .map_err(|_| std::io::Error::other("readiness probe failed"))?
}

fn explicit_boolean_environment(name: &str) -> std::io::Result<bool> {
    match std::env::var(name) {
        Ok(value) => parse_explicit_boolean(Some(&value)),
        Err(std::env::VarError::NotPresent) => parse_explicit_boolean(None),
        Err(std::env::VarError::NotUnicode(_)) => {
            Err(std::io::Error::other("invalid boolean configuration"))
        }
    }
}

fn parse_explicit_boolean(value: Option<&str>) -> std::io::Result<bool> {
    match value {
        Some(value) if value.eq_ignore_ascii_case("true") => Ok(true),
        Some(value) if value.eq_ignore_ascii_case("false") => Ok(false),
        None => Ok(false),
        Some(_) => Err(std::io::Error::other("invalid boolean configuration")),
    }
}

#[cfg(unix)]
async fn shutdown_signal() {
    use tokio::signal::unix::{SignalKind, signal};

    let terminate = signal(SignalKind::terminate());
    if let Ok(mut terminate) = terminate {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = terminate.recv() => {}
        }
    } else {
        let _ = tokio::signal::ctrl_c().await;
    }
}

#[cfg(not(unix))]
async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

async fn durable_feature_locks(
    limits: &OwsBootstrapLimits,
) -> std::io::Result<Option<Arc<dyn tastegeo_wfs::FeatureLockBackend>>> {
    let schema = std::env::var("GEOSERVER_RS_LOCK_SCHEMA");
    let prefix = std::env::var("GEOSERVER_RS_LOCK_PREFIX");
    let (schema, prefix) = match (schema, prefix) {
        (Err(std::env::VarError::NotPresent), Err(std::env::VarError::NotPresent)) => {
            return Ok(None);
        }
        (Ok(schema), Ok(prefix)) => (schema, prefix),
        _ => {
            return Err(std::io::Error::other(
                "incomplete feature-lock configuration",
            ));
        }
    };
    let connection_url = std::env::var("POSTGIS_URL")
        .map_err(|_| std::io::Error::other("feature-lock database configuration unavailable"))?;
    let tables = LockTableNames::new(&schema, &prefix)
        .map_err(|_| std::io::Error::other("invalid feature-lock table configuration"))?;
    let max_features = usize::try_from(limits.max_features).unwrap_or(usize::MAX);
    let backend = PostgisFeatureLockBackend::connect(
        &connection_url,
        tables,
        max_features,
        max_features.saturating_mul(10),
        max_features,
        Duration::from_hours(1),
    )
    .await
    .map_err(|_| std::io::Error::other("feature-lock backend bootstrap failed"))?;
    Ok(Some(Arc::new(backend)))
}

fn durable_feature_versions(
    data_dir: &Path,
    limits: &OwsBootstrapLimits,
) -> std::io::Result<Option<Arc<tastegeo_wfs::FeatureVersionManager>>> {
    let Some(raw_path) = std::env::var_os("GEOSERVER_RS_FEATURE_HISTORY_PATH") else {
        return Ok(None);
    };
    if limits.read_only_files {
        return Err(std::io::Error::other(
            "GEOSERVER_RS_FEATURE_HISTORY_PATH cannot be used with TASTEGEO_CLUSTER_SYNC_SECONDS: servers do not share feature history",
        ));
    }
    let path = std::path::PathBuf::from(raw_path);
    if !path.is_absolute() {
        return Err(std::io::Error::other(
            "feature history path must be absolute",
        ));
    }
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::other("feature history path is invalid"))?;
    let canonical_parent = parent
        .canonicalize()
        .map_err(|_| std::io::Error::other("feature history parent is unavailable"))?;
    let canonical_data_dir = data_dir
        .canonicalize()
        .map_err(|_| std::io::Error::other("data directory is unavailable"))?;
    if canonical_parent.starts_with(canonical_data_dir) {
        return Err(std::io::Error::other(
            "feature history must be outside the source data directory",
        ));
    }
    let max_features =
        usize::try_from(limits.max_features.saturating_mul(10)).unwrap_or(usize::MAX);
    let manager =
        tastegeo_wfs::FeatureVersionManager::open_file(path, max_features, 64, 64 * 1024 * 1024)
            .map_err(|_| std::io::Error::other("feature history bootstrap failed"))?;
    Ok(Some(Arc::new(manager)))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::ffi::OsStr;
    use std::net::{Ipv4Addr, SocketAddr};
    use std::path::Path;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::{
        NativeRuntimeBackends, StartupMode, parse_explicit_boolean, parse_feature_scan_limit,
        parse_listener_address, parse_local_roles, parse_startup_mode, parse_tile_cache_limits,
        parse_trusted_proxies, probe_address, readiness_probe, recover_durable_runtime,
        validate_native_data_dir, validate_tile_cache_root,
    };

    #[test]
    fn trusted_proxies_are_addresses_and_networks() {
        let networks = parse_trusted_proxies("10.0.0.0/8, 192.168.0.5,, ::1").unwrap();
        assert_eq!(
            networks.iter().map(ToString::to_string).collect::<Vec<_>>(),
            ["10.0.0.0/8", "192.168.0.5/32", "::1/128"]
        );
        assert!(parse_trusted_proxies("proxy.local").is_err());
    }

    async fn empty_bootstrap() -> tastegeo_server::OwsBootstrap {
        tastegeo_server::bootstrap_ows_from_catalog_with_runtime_backends(
            tastegeo_catalog::Catalog::default(),
            "http://localhost/ows".to_owned(),
            &tastegeo_server::OwsBootstrapLimits::default(),
            None,
            None,
            None,
        )
        .await
        .unwrap()
    }

    async fn recover_for_test(
        data_dir: &Path,
        state_path: std::ffi::OsString,
        imported: tastegeo_server::OwsBootstrap,
    ) -> std::io::Result<(
        tastegeo_server::OwsBootstrap,
        Option<tastegeo_server::DurableRestStateStore>,
    )> {
        recover_durable_runtime(
            data_dir,
            Some(state_path),
            imported,
            "http://localhost/ows".to_owned(),
            &tastegeo_server::OwsBootstrapLimits::default(),
            &NativeRuntimeBackends::default(),
        )
        .await
        .map(|(bootstrap, store, _rules, _directory)| (bootstrap, store))
    }

    #[test]
    fn startup_mode_accepts_only_the_exact_health_check_command() {
        assert_eq!(parse_startup_mode(None, false).unwrap(), StartupMode::Serve);
        assert_eq!(
            parse_startup_mode(Some(OsStr::new("--health-check")), false).unwrap(),
            StartupMode::HealthCheck
        );
        assert!(parse_startup_mode(Some(OsStr::new("--help")), false).is_err());
        assert!(parse_startup_mode(Some(OsStr::new("--health-check")), true).is_err());
    }

    #[test]
    fn macos_app_start_needs_the_bundled_node_and_script() {
        let app = tempfile::tempdir().unwrap();
        let contents = app.path().join("Contents");
        let executable = contents.join("MacOS/tastegeo-server");
        assert_eq!(super::macos_app_start(&executable), None);
        let node = contents.join("Resources/node/bin/node");
        let script = contents.join("Resources/admin/scripts/start-macos.mjs");
        for file in [&node, &script] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, b"").unwrap();
        }
        assert_eq!(super::macos_app_start(&executable), Some((node, script)));
    }

    #[test]
    fn probe_address_uses_loopback_and_preserves_the_listener_port() {
        let configured = SocketAddr::from(([0, 0, 0, 0], 8081));
        assert_eq!(
            probe_address(configured),
            SocketAddr::new(Ipv4Addr::LOCALHOST.into(), 8081)
        );
    }

    #[tokio::test]
    async fn readiness_probe_accepts_only_a_complete_success_status_line() {
        async fn run(response: &'static [u8]) -> std::io::Result<()> {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = [0_u8; 256];
                let _ = stream.read(&mut request).await.unwrap();
                stream.write_all(response).await.unwrap();
            });
            let result = readiness_probe(address).await;
            server.await.unwrap();
            result
        }

        assert!(
            run(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                .await
                .is_ok()
        );
        assert!(
            run(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n")
                .await
                .is_err()
        );
        assert!(run(b"HTTP/1.1 200").await.is_err());
    }

    #[test]
    fn listen_address_defaults_to_loopback_and_accepts_explicit_container_bind() {
        assert_eq!(
            parse_listener_address(None).unwrap().to_string(),
            "127.0.0.1:8081"
        );
        assert_eq!(
            parse_listener_address(Some("0.0.0.0:8081"))
                .unwrap()
                .to_string(),
            "0.0.0.0:8081"
        );
    }

    #[test]
    fn listen_address_rejects_hostnames_missing_ports_and_trailing_data() {
        for invalid in ["localhost:8081", "127.0.0.1", "127.0.0.1:8081/path"] {
            assert!(parse_listener_address(Some(invalid)).is_err());
        }
    }

    #[test]
    fn boolean_configuration_is_explicit_and_fail_closed() {
        assert!(!parse_explicit_boolean(None).unwrap());
        assert!(parse_explicit_boolean(Some("TRUE")).unwrap());
        assert!(!parse_explicit_boolean(Some("false")).unwrap());
        assert!(parse_explicit_boolean(Some("1")).is_err());
    }

    #[test]
    fn tile_cache_requires_an_existing_absolute_directory_outside_data_dir() {
        let data_parent = tempfile::tempdir().unwrap();
        let data_dir = data_parent.path().join("data");
        let cache_dir = data_parent.path().join("cache");
        std::fs::create_dir_all(data_dir.join("nested-cache")).unwrap();
        std::fs::create_dir_all(&cache_dir).unwrap();
        assert_eq!(
            validate_tile_cache_root(&data_dir, &cache_dir).unwrap(),
            cache_dir.canonicalize().unwrap()
        );
        assert!(validate_tile_cache_root(&data_dir, Path::new("relative-cache")).is_err());
        assert!(validate_tile_cache_root(&data_dir, &data_dir.join("nested-cache")).is_err());
        assert!(validate_tile_cache_root(&data_dir, &data_parent.path().join("missing")).is_err());
    }

    #[test]
    fn native_data_dir_requires_an_existing_absolute_directory() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(
            validate_native_data_dir(directory.path()).unwrap(),
            directory.path().canonicalize().unwrap()
        );
        assert!(validate_native_data_dir(Path::new("relative-data")).is_err());
        assert!(validate_native_data_dir(&directory.path().join("missing")).is_err());
    }

    #[test]
    fn tile_cache_limits_are_bounded_decimal_and_internally_consistent() {
        assert_eq!(
            parse_tile_cache_limits(None, None).unwrap(),
            (4 * 1024 * 1024, 1024 * 1024 * 1024)
        );
        assert_eq!(
            parse_tile_cache_limits(Some("1024"), Some("4096")).unwrap(),
            (1024, 4096)
        );
        for (tile, total) in [
            (Some("0"), Some("4096")),
            (Some("+1"), Some("4096")),
            (Some(" 1"), Some("4096")),
            (Some("67108865"), Some("67108865")),
            (Some("4096"), Some("1024")),
            (Some("1024"), Some("1099511627777")),
        ] {
            assert!(parse_tile_cache_limits(tile, total).is_err());
        }
    }

    #[test]
    fn feature_scan_limit_is_decimal_bounded_and_covers_output_limit() {
        assert_eq!(
            parse_feature_scan_limit(None, 10_000, 1_000_000).unwrap(),
            1_000_000
        );
        assert_eq!(
            parse_feature_scan_limit(Some("25000"), 10_000, 1_000_000).unwrap(),
            25_000
        );
        for invalid in ["", "0", "9999", "+10000", " 10000", "100000001"] {
            assert!(parse_feature_scan_limit(Some(invalid), 10_000, 1_000_000).is_err());
        }
    }

    #[tokio::test]
    async fn durable_startup_recovers_settings_and_rejects_corruption() {
        let data_dir = tempfile::tempdir().unwrap();
        let state_dir = tempfile::tempdir().unwrap();
        let state_path = state_dir.path().join("runtime.json");
        let store = tastegeo_server::DurableRestStateStore::new(
            state_path.clone(),
            data_dir.path(),
            1024 * 1024,
        )
        .unwrap();
        let mut state =
            tastegeo_server::DurableRestState::new(tastegeo_catalog::Catalog::default());
        state.catalog.workspaces.insert(
            "demo".to_owned(),
            tastegeo_catalog::Workspace {
                name: "demo".to_owned(),
            },
        );
        state.catalog.stores.insert(
            "demo:pending".to_owned(),
            tastegeo_catalog::Store {
                name: "demo:pending".to_owned(),
                workspace: "demo".to_owned(),
                endpoint: tastegeo_catalog::StoreEndpoint::File {
                    root: "pending".to_owned(),
                },
                kind: tastegeo_catalog::StoreKind::Vector,
                native_schema: None,
                expose_primary_keys: None,
            },
        );
        state.wms = Some(tastegeo_server::RuntimeServiceSettings {
            disabled_versions: Vec::new(),
            enabled: true,
            title: "Recovered WMS".to_owned(),
            abstract_text: "Recovered state".to_owned(),
            service_level: None,
            max_features: None,
            feature_bounding: false,
        });
        store.save(&state).unwrap();
        let imported = empty_bootstrap().await;
        let (recovered, durable) = recover_for_test(
            data_dir.path(),
            state_path.clone().into_os_string(),
            imported,
        )
        .await
        .unwrap();
        assert!(durable.is_some());
        assert!(recovered.configured.stores.contains_key("demo:pending"));
        assert_eq!(
            recovered
                .handler
                .service_settings(tastegeo_ogc_common::Service::Wms)
                .unwrap()
                .title,
            "Recovered WMS"
        );

        let mut newer = state;
        newer.wms.as_mut().unwrap().title = "Newer WMS".to_owned();
        store.save(&newer).unwrap();
        std::fs::write(&state_path, b"{").unwrap();
        let imported = empty_bootstrap().await;
        let (fallback, _) = recover_for_test(
            data_dir.path(),
            state_path.clone().into_os_string(),
            imported,
        )
        .await
        .unwrap();
        assert_eq!(
            fallback
                .handler
                .service_settings(tastegeo_ogc_common::Service::Wms)
                .unwrap()
                .title,
            "Recovered WMS"
        );
        assert!(store.load().is_ok());

        std::fs::write(&state_path, b"{").unwrap();
        let mut backup_path = state_path.as_os_str().to_os_string();
        backup_path.push(".bak");
        std::fs::write(std::path::PathBuf::from(backup_path), b"{").unwrap();
        let imported = empty_bootstrap().await;
        assert!(
            recover_for_test(data_dir.path(), state_path.into_os_string(), imported,)
                .await
                .is_err()
        );
    }

    #[test]
    fn local_roles_are_closed_unique_and_non_ambiguous() {
        assert_eq!(
            parse_local_roles("reader,administrator").unwrap(),
            BTreeSet::from(["administrator".to_owned(), "reader".to_owned()])
        );
        for invalid in ["", "reader,reader", "reader, administrator", "owner"] {
            assert!(parse_local_roles(invalid).is_err());
        }
    }
}
