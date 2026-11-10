//! Catalog binding under the shared asynchronous recovery/mutation gate.
use super::*;

pub(super) async fn dispatch(
    active: Arc<std::sync::RwLock<RuntimeSnapshot>>,
    context: RequestContext,
    body: Vec<u8>,
    principal: Option<Principal>,
    mut command: tastegeo_datastore_api::EditRecoveryCommand,
    intent: (tastegeo_datastore_api::EditIntent, u8),
) -> Result<OwsServiceResponse, OgcException> {
    // The caller holds the shared asynchronous mutation gate. Clone the active
    // snapshot briefly; never hold a synchronous lock while waiting on database IO.
    let (handler, catalog) = {
        let snapshot = active
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (Arc::clone(&snapshot.handler), snapshot.catalog.clone())
    };
    if let Some(catalog) = &catalog {
        bind(catalog, &mut command);
    }
    edit_operations::CATALOG
        .scope(
            catalog,
            edit_operations::CONTROL.scope(
                command,
                edit_operations::INTENT
                    .scope(intent, handler.handle(&context, &body, principal.as_ref())),
            ),
        )
        .await
}

fn bind(
    catalog: &tastegeo_catalog::Catalog,
    command: &mut tastegeo_datastore_api::EditRecoveryCommand,
) {
    let resolver = tastegeo_security::SecretResolver::new(tastegeo_security::ProcessEnvironment);
    bind_using(catalog, command, |reference| {
        resolver
            .resolve(reference)
            .ok()
            .map(|secret| format!("{:x}", Sha256::digest(secret.expose().as_bytes())))
    });
}

fn bind_using(
    catalog: &tastegeo_catalog::Catalog,
    command: &mut tastegeo_datastore_api::EditRecoveryCommand,
    fingerprint: impl Fn(&tastegeo_catalog::SecretReference) -> Option<String>,
) {
    let mut connections = std::collections::BTreeSet::new();
    let selected = edit_operations::TARGET
        .try_with(Clone::clone)
        .ok()
        .flatten();
    let mut layers = Vec::new();
    command.required_targets.clear();
    command.catalog_error = None;
    // WFS publishes feature resources even when the separate map-layer entry was
    // removed. Measuring catalog.layers alone would leave these editable types out.
    for resource in catalog.resources.values() {
        if resource.kind != tastegeo_catalog::ResourceKind::Feature {
            continue;
        }
        // SQL views are read-only in the PostGIS adapter.
        if catalog
            .resource_metadata
            .get(&resource.name)
            .is_some_and(|m| m.virtual_table.is_some())
        {
            continue;
        }
        let (schema, table, fingerprint) = match recovery_target(catalog, resource, &fingerprint) {
            Ok(Some(target)) => target,
            Ok(None) => continue,
            Err(error) => {
                command.catalog_error = Some(error.into());
                continue;
            }
        };
        if selected
            .as_ref()
            .is_some_and(|target| target != &namespace(&fingerprint))
        {
            continue;
        }
        connections.insert(fingerprint.clone());
        command
            .required_targets
            .push((schema.clone(), table.clone()));
        layers.push(serde_json::json!({"layer":resource.name,"store":resource.store,"schema":schema,"table":table,"connectionFingerprint":fingerprint}));
    }
    // Never silently exclude another connection which may alias the same database.
    // This bounded single-database protocol requires one explicit connection contract.
    if connections.len() != 1 || layers.is_empty() || layers.len() > 512 {
        command.catalog_error = Some("CATALOG_CONNECTION_SCOPE_UNSUPPORTED".into());
    }
    command.required_targets.sort();
    command.required_targets.dedup();
    command.catalog = serde_json::json!({"fingerprint":format!("{:x}",Sha256::digest(serde_json::to_vec(catalog).unwrap_or_default())),"layers":layers}).to_string();
}

fn namespace(fingerprint: &str) -> String {
    format!(
        "{:x}",
        Sha256::digest(format!("tastegeo-edit-target:v2:{fingerprint}"))
    )
}

/// Binds the parsed (authorized) transaction targets to one current physical connection.
pub(super) fn target_namespace(targets: &[String]) -> Option<String> {
    let catalog = edit_operations::CATALOG
        .try_with(Clone::clone)
        .ok()
        .flatten()?;
    let resolver = tastegeo_security::SecretResolver::new(tastegeo_security::ProcessEnvironment);
    let mut connections = std::collections::BTreeSet::new();
    for target in targets {
        let resource = catalog.resources.get(target)?;
        let (_, _, fingerprint) = recovery_target(&catalog, resource, &|reference| {
            resolver
                .resolve(reference)
                .ok()
                .map(|secret| format!("{:x}", Sha256::digest(secret.expose().as_bytes())))
        })
        .ok()??;
        connections.insert(namespace(&fingerprint));
    }
    (connections.len() == 1)
        .then(|| connections.into_iter().next())
        .flatten()
}

fn recovery_target(
    catalog: &tastegeo_catalog::Catalog,
    resource: &tastegeo_catalog::Resource,
    fingerprint: &impl Fn(&tastegeo_catalog::SecretReference) -> Option<String>,
) -> Result<Option<(String, String, String)>, &'static str> {
    use tastegeo_catalog::StoreEndpoint;
    let store = catalog
        .stores
        .get(&resource.store)
        .ok_or("CATALOG_UNAVAILABLE")?;
    match &store.endpoint {
        StoreEndpoint::Database { connection } => Ok(Some((
            store.native_schema.clone().ok_or("CATALOG_UNAVAILABLE")?,
            resource.native_name.clone().ok_or("CATALOG_UNAVAILABLE")?,
            fingerprint(connection).ok_or("CATALOG_UNAVAILABLE")?,
        ))),
        StoreEndpoint::File { root } => {
            if !catalog
                .file_store_options
                .get(&resource.store)
                .is_some_and(|v| v.writable)
            {
                return Ok(None);
            }
            let path = std::path::Path::new(root)
                .canonicalize()
                .map_err(|_| "CATALOG_UNAVAILABLE")?;
            if !path.is_file()
                || !path.extension().is_some_and(|v| {
                    v.eq_ignore_ascii_case("gpkg") || v.eq_ignore_ascii_case("shp")
                })
            {
                return Err("CATALOG_CONNECTION_SCOPE_UNSUPPORTED");
            }
            Ok(Some((
                "main".into(),
                resource.native_name.clone().ok_or("CATALOG_UNAVAILABLE")?,
                format!(
                    "{:x}",
                    Sha256::digest(
                        if path
                            .extension()
                            .is_some_and(|v| v.eq_ignore_ascii_case("shp"))
                        {
                            format!(
                                "shapefile:{}:{:?}",
                                path.to_string_lossy(),
                                catalog.file_store_options.get(&resource.store)
                            )
                        } else {
                            format!("geopackage:{}", path.to_string_lossy())
                        }
                        .as_bytes()
                    )
                ),
            )))
        }
        _ => Err("CATALOG_CONNECTION_SCOPE_UNSUPPORTED"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn versioned_recovery_selects_only_its_database_and_rejects_changed_target() {
        let mut c = catalog();
        let mut store = c.stores["ws:db"].clone();
        store.name = "ws:other".into();
        store.endpoint = tastegeo_catalog::StoreEndpoint::Database {
            connection: tastegeo_catalog::SecretReference::environment("OTHER_URL").unwrap(),
        };
        c.stores.insert(store.name.clone(), store);
        let mut resource = c.resources["ws:points"].clone();
        resource.name = "ws:other".into();
        resource.native_name = Some("other_table".into());
        resource.store = "ws:other".into();
        c.resources.insert(resource.name.clone(), resource);
        for (selected, table) in [
            ("TEST_RECOVERY_URL", Some("points")),
            ("OTHER_URL", Some("other_table")),
            ("unknown", None),
        ] {
            let mut command = command();
            edit_operations::TARGET
                .scope(Some(namespace(selected)), async {
                    bind_using(&c, &mut command, |reference| {
                        reference.variable_name().map(str::to_owned)
                    });
                })
                .await;
            assert_eq!(command.catalog_error.is_none(), table.is_some());
            if let Some(table) = table {
                assert_eq!(
                    command.required_targets,
                    vec![("public".into(), table.into())]
                );
            }
        }
    }
    fn command() -> tastegeo_datastore_api::EditRecoveryCommand {
        tastegeo_datastore_api::EditRecoveryCommand {
            next_revision: String::new(),
            action: "capture".into(),
            revision: String::new(),
            generation: String::new(),
            actor: String::new(),
            external_generation: String::new(),
            expected_manifest: String::new(),
            recovery_set: String::new(),
            trusted_set_digest: String::new(),
            observed_backup_digest: String::new(),
            restore_completed: false,
            catalog: "{}".into(),
            required_targets: Vec::new(),
            catalog_error: None,
        }
    }
    fn catalog() -> tastegeo_catalog::Catalog {
        use tastegeo_catalog::*;
        let mut c = Catalog::default();
        c.stores.insert(
            "ws:db".into(),
            Store {
                name: "ws:db".into(),
                workspace: "ws".into(),
                kind: StoreKind::Vector,
                native_schema: Some("public".into()),
                expose_primary_keys: None,
                endpoint: StoreEndpoint::Database {
                    connection: SecretReference::environment("TEST_RECOVERY_URL").unwrap(),
                },
            },
        );
        c.resources.insert(
            "ws:points".into(),
            Resource {
                name: "ws:points".into(),
                store: "ws:db".into(),
                native_crs: None,
                kind: ResourceKind::Feature,
                native_name: Some("points".into()),
            },
        );
        for name in ["ws:points", "ws:alias"] {
            c.layers.insert(
                name.into(),
                Layer {
                    name: name.into(),
                    resource: "ws:points".into(),
                    default_style: None,
                    queryable: true,
                },
            );
        }
        c
    }
    #[test]
    fn opted_in_file_targets_are_bound_and_readonly_files_do_not_expand_the_write_scope() {
        use tastegeo_catalog::{FileStoreOptions, StoreEndpoint};
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("recovery.gpkg");
        std::fs::write(&path, b"owned fixture").unwrap();
        let mut c = catalog();
        let store = c.stores.get_mut("ws:db").unwrap();
        store.endpoint = StoreEndpoint::File {
            root: path.to_string_lossy().into_owned(),
        };
        store.native_schema = None;
        c.file_store_options.insert(
            "ws:db".into(),
            FileStoreOptions {
                writable: true,
                ..Default::default()
            },
        );
        let mut a = command();
        bind_using(&c, &mut a, |_| None);
        assert!(a.catalog_error.is_none());
        assert_eq!(a.required_targets, vec![("main".into(), "points".into())]);
        c.file_store_options.clear();
        bind_using(&c, &mut a, |_| None);
        assert!(a.catalog_error.is_some());
        assert_eq!(a.required_targets, [] as [(String, String); 0]);
    }
    #[test]
    fn catalog_binding_deduplicates_targets_but_binds_aliases_connection_and_catalog() {
        let mut c = catalog();
        let mut a = command();
        bind_using(&c, &mut a, |_| Some("first".into()));
        assert!(a.catalog_error.is_none());
        assert_eq!(a.required_targets, vec![("public".into(), "points".into())]);
        let original = a.catalog.clone();
        bind_using(&c, &mut a, |_| Some("second".into()));
        assert_ne!(a.catalog, original);
        c.layers.remove("ws:alias");
        bind_using(&c, &mut a, |_| Some("first".into()));
        assert_ne!(a.catalog, original);
        c.resources.get_mut("ws:points").unwrap().native_name = None;
        bind_using(&c, &mut a, |_| Some("first".into()));
        assert!(a.catalog_error.is_some());
    }
    #[test]
    fn missing_connection_and_multiple_connection_contracts_fail_closed() {
        let mut c = catalog();
        let mut a = command();
        bind_using(&c, &mut a, |_| None);
        assert!(a.catalog_error.is_some());
        let mut store = c.stores["ws:db"].clone();
        store.name = "ws:other".into();
        store.endpoint = tastegeo_catalog::StoreEndpoint::Database {
            connection: tastegeo_catalog::SecretReference::environment("OTHER_URL").unwrap(),
        };
        c.stores.insert(store.name.clone(), store);
        let mut r = c.resources["ws:points"].clone();
        r.name = "ws:other".into();
        r.store = "ws:other".into();
        c.resources.insert(r.name.clone(), r);
        c.layers.get_mut("ws:alias").unwrap().resource = "ws:other".into();
        bind_using(&c, &mut a, |reference| {
            reference.variable_name().map(str::to_owned)
        });
        assert_eq!(
            a.catalog_error.as_deref(),
            Some("CATALOG_CONNECTION_SCOPE_UNSUPPORTED")
        );
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn database_wait_does_not_hold_a_synchronous_snapshot_lock() {
        struct Paused {
            entered: Arc<tokio::sync::Notify>,
            finish: Arc<tokio::sync::Notify>,
        }
        #[async_trait]
        impl OwsHandler for Paused {
            async fn handle(
                &self,
                _: &RequestContext,
                _: &[u8],
                _: Option<&Principal>,
            ) -> Result<OwsServiceResponse, OgcException> {
                self.entered.notify_one();
                self.finish.notified().await;
                Ok(OwsServiceResponse {
                    status: StatusCode::OK,
                    content_type: "application/json",
                    body: Vec::new(),
                    stream: None,
                    cancellation: None,
                })
            }
        }
        let entered = Arc::new(tokio::sync::Notify::new());
        let finish = Arc::new(tokio::sync::Notify::new());
        let active = Arc::new(std::sync::RwLock::new(RuntimeSnapshot {
            handler: Arc::new(Paused {
                entered: Arc::clone(&entered),
                finish: Arc::clone(&finish),
            }),
            catalog: None,
            generation: 0,
        }));
        let context = RequestContext::from_query(
            "pin".into(),
            b"service=WFS&request=GetFeature&version=2.0.0",
        )
        .unwrap();
        let intent = tastegeo_datastore_api::EditIntent {
            generation: String::new(),
            key: String::new(),
            scope: String::new(),
            digest: String::new(),
        };
        let task = tokio::spawn(dispatch(
            Arc::clone(&active),
            context,
            Vec::new(),
            None,
            command(),
            (intent, 3),
        ));
        tokio::time::timeout(std::time::Duration::from_secs(5), entered.notified())
            .await
            .unwrap();
        assert!(
            active.try_write().is_ok(),
            "database IO must not block a Tokio worker on the synchronous snapshot lock"
        );
        finish.notify_one();
        assert_eq!(task.await.unwrap().unwrap().status, StatusCode::OK);
        assert!(
            active.try_write().is_ok(),
            "pin must release after database completion"
        );
    }
    #[test]
    fn wfs_feature_resources_remain_protected_without_map_layer_entries() {
        let mut c = catalog();
        c.layers.clear();
        let mut a = command();
        bind_using(&c, &mut a, |_| Some("one".into()));
        assert!(a.catalog_error.is_none());
        assert_eq!(a.required_targets, vec![("public".into(), "points".into())]);
        assert!(a.catalog.contains("ws:points"));
    }
    struct GateHandler;
    #[async_trait]
    impl OwsHandler for GateHandler {
        async fn handle(
            &self,
            _: &RequestContext,
            _: &[u8],
            _: Option<&Principal>,
        ) -> Result<OwsServiceResponse, OgcException> {
            Err(wfs_exception(&tastegeo_wfs::WfsError::InvalidQuery))
        }
    }
    #[tokio::test]
    async fn rest_and_reload_share_the_recovery_mutation_gate() {
        let runtime = Arc::new(ReloadableOwsHandler::new_with_catalog(
            Arc::new(GateHandler),
            catalog(),
        ));
        let state = AppState::new(RequestLimits::default()).with_rest_catalog(Arc::clone(&runtime));
        assert!(Arc::ptr_eq(
            &state.catalog_mutation_gate,
            &runtime.mutation_gate
        ));
        let guard = state.catalog_mutation_gate.lock().await;
        assert!(runtime.mutation_gate.try_lock().is_err());
        drop(guard);
        assert!(runtime.mutation_gate.try_lock().is_ok());
    }
}
