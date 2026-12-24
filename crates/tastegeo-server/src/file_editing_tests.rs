use tastegeo_datastore_api::{Capability, QueryContext};

const FILE_GENERATION: &str = "f628403a-5181-48d9-ab04-a28600000001";

fn shapefile_fixture() -> (tempfile::TempDir, std::path::PathBuf) {
    use base64::Engine as _;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("roads.shp");
    for extension in ["shp", "shx", "dbf", "prj"] {
        let encoded =
            std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
                format!("../../tests/fixtures/shapefile/states.{extension}.b64"),
            ))
            .unwrap();
        let encoded = encoded
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>();
        std::fs::write(
            path.with_extension(extension),
            base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .unwrap(),
        )
        .unwrap();
    }
    (directory, path)
}

#[tokio::test]
async fn shapefile_preparation_consent_routes_writes_and_missing_source_diagnostics() {
    use futures_util::TryStreamExt;
    use tastegeo_datastore_api::{Query, TransactionMode, Value};
    let (_directory, path) = shapefile_fixture();
    let before = std::fs::read(&path).unwrap();
    let enabled = file_catalog(&path, true);
    let blocked = assemble_vector_stores_with_file_edit_generation(&enabled, Some(FILE_GENERATION))
        .await
        .unwrap();
    assert!(!blocked.vector_stores.contains_key("demo:file"));
    assert_eq!(blocked.issues[0].code, "shapefile-edit-fence-unavailable");
    assert_eq!(std::fs::read(&path).unwrap(), before);
    file_preparation::prepare_existing(&path, FILE_GENERATION).unwrap();
    let assembled =
        assemble_vector_stores_with_file_edit_generation(&enabled, Some(FILE_GENERATION))
            .await
            .unwrap();
    assert_eq!(assembled.issues, [] as [StoreAssemblyIssue; 0]);
    let store = &assembled.vector_stores["demo:file"];
    assert!(
        store
            .transaction_capabilities(&["demo:roads".into()])
            .unwrap()
            .supports(Capability::Transactions)
    );
    let mut c = QueryContext::new("shapefile-route", 1000);
    c.recovery_generation = Some(FILE_GENERATION.into());
    let mut q = Query {
        type_name: "demo:roads".into(),
        properties: None,
        predicate: None,
        bbox: None,
        sort: vec![],
        offset: 0,
        limit: Some(1),
    };
    let rows: Vec<_> = store
        .query(&c, q.clone())
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    let field = rows[0]
        .values
        .iter()
        .find(|(_, v)| matches!(v, Value::String(_)))
        .unwrap()
        .0
        .clone();
    q.predicate = Some(tastegeo_datastore_api::Predicate::ResourceId(
        rows[0].id.clone(),
    ));
    let mut tx = store.begin(&c, TransactionMode::ReadWrite).await.unwrap();
    assert_eq!(
        tx.update(
            &c,
            q.clone(),
            std::collections::BTreeMap::from([(field.clone(), Value::String("N".into()))])
        )
        .await
        .unwrap(),
        1
    );
    tx.commit().await.unwrap();
    let rows: Vec<_> = store
        .query(&c, q)
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    assert_eq!(rows[0].values[&field], Value::String("N".into()));
    std::fs::remove_file(&path).unwrap();
    let reopened =
        assemble_vector_stores_with_file_edit_generation(&enabled, Some(FILE_GENERATION))
            .await
            .unwrap();
    assert_eq!(reopened.issues, [] as [StoreAssemblyIssue; 0]);
    assert!(reopened.vector_stores.contains_key("demo:file"));
    assert!(!path.exists());
}

struct HeldFileHandler {
    entered: Arc<tokio::sync::Notify>,
    finish: Arc<tokio::sync::Notify>,
    intent_seen: Arc<AtomicBool>,
}

#[async_trait]
impl OwsHandler for HeldFileHandler {
    async fn handle(
        &self,
        _context: &RequestContext,
        _body: &[u8],
        _principal: Option<&Principal>,
    ) -> Result<OwsServiceResponse, OgcException> {
        self.intent_seen.store(
            edit_operations::INTENT
                .try_with(|(intent, mode)| intent.scope == "owned-scope" && *mode == 0)
                .unwrap_or(false),
            Ordering::Release,
        );
        self.entered.notify_one();
        self.finish.notified().await;
        Ok(OwsServiceResponse {
            status: StatusCode::OK,
            content_type: "text/plain",
            body: b"committed".to_vec(),
            stream: None,
            cancellation: None,
        })
    }
}

#[tokio::test]
async fn response_loss_keeps_file_catalog_lease_and_authenticated_intent_until_completion() {
    let entered = Arc::new(tokio::sync::Notify::new());
    let finish = Arc::new(tokio::sync::Notify::new());
    let seen = Arc::new(AtomicBool::new(false));
    let handler: Arc<dyn OwsHandler> = Arc::new(HeldFileHandler {
        entered: entered.clone(),
        finish: finish.clone(),
        intent_seen: seen.clone(),
    });
    let gate = Arc::new(tokio::sync::Mutex::new(()));
    let lease = gate.clone().lock_owned().await;
    let context = RequestContext::from_query(
        "lost-file-response".into(),
        b"SERVICE=WFS&VERSION=2.0.0&REQUEST=Transaction",
    )
    .unwrap();
    let intent = tastegeo_datastore_api::EditIntent {
        generation: FILE_GENERATION.into(),
        key: "owned-key".into(),
        scope: "owned-scope".into(),
        digest: "a".repeat(64),
    };
    let request = tokio::spawn(edit_operations::INTENT.scope(
        (intent, 0),
        handle_file_transaction_with_lease(handler, context, axum::body::Bytes::new(), None, lease),
    ));
    entered.notified().await;
    request.abort();
    assert!(request.await.unwrap_err().is_cancelled());
    assert!(gate.try_lock().is_err());
    assert!(seen.load(Ordering::Acquire));
    finish.notify_one();
    let _lease = tokio::time::timeout(Duration::from_secs(2), gate.lock())
        .await
        .unwrap();
}

#[tokio::test]
async fn queued_file_transaction_resolves_handler_after_catalog_disable_lease() {
    let (_directory, path) = file_fixture();
    let runtime = Arc::new(ReloadableOwsHandler::new_with_catalog(
        Arc::new(NamedOwsHandler("old-writable-handler")),
        file_catalog(&path, true),
    ));
    let grant = tastegeo_security::Grant {
        role: "reader".into(),
        action: Action::Write,
        resource: SecuredResource {
            service: "WFS".into(),
            workspace: None,
            layer: None,
        },
    };
    let app = router(
        AppState::new(RequestLimits::default())
            .with_security(
                Arc::new(TestAuthenticator),
                Arc::new(Policy::new(vec![grant])),
            )
            .with_rest_catalog(runtime.clone())
            .with_ows_handler(runtime.clone()),
    );
    let lease = runtime.mutation_gate.clone().lock_owned().await;
    let mut pending = tokio::spawn(async move {
        app.oneshot(
            Request::get("/wfs?SERVICE=WFS&VERSION=2.0.0&REQUEST=Transaction")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
    });
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut pending)
            .await
            .is_err()
    );
    let staged = runtime
        .stage_catalog_mutation(|runtime| {
            runtime.update_file_store_settings_with_writes(
                "demo",
                "file",
                "file",
                None,
                None,
                None,
                Some(false),
            )
        })
        .unwrap();
    runtime
        .commit_staged_catalog(staged, Arc::new(NamedOwsHandler("new-readonly-handler")))
        .unwrap();
    drop(lease);
    let response = pending.await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        to_bytes(response.into_body(), 65536)
            .await
            .unwrap()
            .as_ref(),
        b"new-readonly-handler"
    );
}

fn file_catalog(path: &std::path::Path, writable: bool) -> tastegeo_catalog::Catalog {
    use tastegeo_catalog::*;
    let mut catalog = Catalog::default();
    catalog.workspaces.insert(
        "demo".into(),
        Workspace {
            name: "demo".into(),
        },
    );
    catalog.namespaces.insert(
        "demo".into(),
        Namespace {
            prefix: "demo".into(),
            uri: "urn:demo".into(),
            workspace: "demo".into(),
        },
    );
    catalog.stores.insert(
        "demo:file".into(),
        Store {
            name: "demo:file".into(),
            workspace: "demo".into(),
            endpoint: StoreEndpoint::File {
                root: path.to_string_lossy().into_owned(),
            },
            kind: StoreKind::Vector,
            native_schema: None,
            expose_primary_keys: Some(false),
        },
    );
    catalog.resources.insert(
        "demo:roads".into(),
        Resource {
            name: "demo:roads".into(),
            store: "demo:file".into(),
            native_crs: Some("EPSG:4326".into()),
            kind: ResourceKind::Feature,
            native_name: Some("roads".into()),
        },
    );
    if writable {
        catalog.file_store_options.insert(
            "demo:file".into(),
            FileStoreOptions {
                writable: true,
                ..Default::default()
            },
        );
    }
    catalog.validate().unwrap();
    catalog
}

fn file_fixture() -> (tempfile::TempDir, std::path::PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("source.gpkg");
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection.execute_batch(r#"
      PRAGMA application_id=1196444487; PRAGMA user_version=10400;
      CREATE TABLE gpkg_spatial_ref_sys(srs_name TEXT NOT NULL,srs_id INTEGER PRIMARY KEY,organization TEXT NOT NULL,organization_coordsys_id INTEGER NOT NULL,definition TEXT NOT NULL,description TEXT);
      CREATE TABLE gpkg_contents(table_name TEXT NOT NULL PRIMARY KEY,data_type TEXT NOT NULL,identifier TEXT UNIQUE,description TEXT DEFAULT '',last_change DATETIME NOT NULL DEFAULT(strftime('%Y-%m-%dT%H:%M:%fZ','now')),min_x DOUBLE,min_y DOUBLE,max_x DOUBLE,max_y DOUBLE,srs_id INTEGER,FOREIGN KEY(srs_id) REFERENCES gpkg_spatial_ref_sys(srs_id));
      CREATE TABLE gpkg_geometry_columns(table_name TEXT NOT NULL,column_name TEXT NOT NULL,geometry_type_name TEXT NOT NULL,srs_id INTEGER NOT NULL,z TINYINT NOT NULL,m TINYINT NOT NULL,PRIMARY KEY(table_name,column_name),UNIQUE(table_name),FOREIGN KEY(table_name) REFERENCES gpkg_contents(table_name),FOREIGN KEY(srs_id) REFERENCES gpkg_spatial_ref_sys(srs_id));
      INSERT INTO gpkg_spatial_ref_sys VALUES('Undefined Cartesian',-1,'NONE',-1,'undefined',NULL),('Undefined Geographic',0,'NONE',0,'undefined',NULL),('WGS 84',4326,'EPSG',4326,'GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433],AUTHORITY["EPSG","4326"]]',NULL);
      CREATE TABLE roads(fid INTEGER PRIMARY KEY,name TEXT NOT NULL,geom POINT);
      INSERT INTO gpkg_contents(table_name,data_type,identifier,srs_id) VALUES('roads','features','roads',4326);
      INSERT INTO gpkg_geometry_columns VALUES('roads','geom','POINT',4326,0,0);
      INSERT INTO roads VALUES(1,'original',NULL);
    "#).unwrap();
    drop(connection);
    (directory, path)
}

#[tokio::test]
async fn assembly_requires_explicit_consent_preparation_and_matching_external_generation() {
    let (_directory, path) = file_fixture();
    let readonly = file_catalog(&path, false);
    let assembled =
        assemble_vector_stores_with_file_edit_generation(&readonly, Some(FILE_GENERATION))
            .await
            .unwrap();
    assert_eq!(assembled.issues, [] as [StoreAssemblyIssue; 0]);
    assert!(!assembled.vector_stores["demo:file"].supports_targeted_transactions());
    let enabled = file_catalog(&path, true);
    let before = std::fs::read(&path).unwrap();
    for generation in [None, Some(FILE_GENERATION)] {
        let blocked = assemble_vector_stores_with_file_edit_generation(&enabled, generation)
            .await
            .unwrap();
        assert!(!blocked.vector_stores.contains_key("demo:file"));
        assert_eq!(blocked.issues[0].code, "geopackage-edit-fence-unavailable");
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
    tastegeo_store_geopackage::EditableGeoPackageStore::initialize(&path, FILE_GENERATION).unwrap();
    let blocked = assemble_vector_stores_with_file_edit_generation(
        &enabled,
        Some("1d6e8c6c-8681-4bf4-a78d-099900000001"),
    )
    .await
    .unwrap();
    assert!(!blocked.vector_stores.contains_key("demo:file"));
    let assembled =
        assemble_vector_stores_with_file_edit_generation(&enabled, Some(FILE_GENERATION))
            .await
            .unwrap();
    assert_eq!(assembled.issues, [] as [StoreAssemblyIssue; 0]);
    let backend = &assembled.vector_stores["demo:file"];
    assert!(
        backend
            .transaction_capabilities(&["demo:roads".into()])
            .unwrap()
            .supports(Capability::Transactions)
    );
    let mut context = QueryContext::new("file-assembly-wfs", 20);
    context.recovery_generation = Some(FILE_GENERATION.into());
    let schema = backend.schema(&context, "demo:roads").await.unwrap();
    assert!(!schema.attributes.iter().any(|a| a.name == "fid"));
    let wfs = tastegeo_wfs::WfsCatalog {
        title: "files".into(),
        abstract_text: String::new(),
        keywords: vec![],
        provider: None,
        namespace_imports: vec![],
        feature_types: vec![tastegeo_wfs::PublishedFeatureType {
            schema_encoding: tastegeo_wfs::SchemaEncodingProfile::GeoServerSimpleFeatures,
            identifier_attributes: vec![],
            name: "demo:roads".into(),
            title: "roads".into(),
            abstract_text: None,
            keywords: vec![],
            wgs84_bounds: None,
            namespace_uri: "urn:demo".into(),
            schema,
            schema_type_hints: std::collections::BTreeMap::new(),
        }],
    };
    let xml=br#"<wfs:Transaction xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:demo="urn:demo" service="WFS" version="2.0.0"><wfs:Insert><demo:roads><demo:name>inserted-through-wfs</demo:name></demo:roads></wfs:Insert></wfs:Transaction>"#;
    let plan = tastegeo_wfs::parse_transaction_xml(
        xml,
        &wfs,
        tastegeo_wfs::TransactionXmlLimits::default(),
    )
    .unwrap();
    let result = tastegeo_wfs::execute_transaction(backend.as_ref(), &context, &plan)
        .await
        .unwrap();
    assert_eq!(result.inserted, 1);
    let connection = rusqlite::Connection::open(&path).unwrap();
    let value: String = connection
        .query_row("SELECT name FROM roads WHERE fid=2", [], |row| row.get(0))
        .unwrap();
    assert_eq!(value, "inserted-through-wfs");
}

#[test]
fn write_consent_requires_state3_and_seals_legacy_backup_after_disable() {
    let (source, path) = file_fixture();
    let state = tempfile::tempdir().unwrap();
    let store = durable_store(state.path(), source.path(), 1024 * 1024);
    let legacy = DurableRestState::new(file_catalog(&path, false));
    store.save(&legacy).unwrap();
    assert_eq!(legacy.schema_version, 1);
    let enabled = DurableRestState::new(file_catalog(&path, true));
    assert_eq!(enabled.schema_version, FILE_EDIT_STATE_SCHEMA_VERSION);
    let mut downgraded = enabled.clone();
    downgraded.schema_version = FILE_OPTIONS_STATE_SCHEMA_VERSION;
    assert_eq!(
        store.save(&downgraded).unwrap_err(),
        DurableRestStateError::UnsupportedSchema
    );
    store.save(&enabled).unwrap();
    assert_eq!(
        store
            .load_path(&store.backup_path())
            .unwrap()
            .unwrap()
            .schema_version,
        FILE_EDIT_STATE_SCHEMA_VERSION
    );
    store.save(&legacy).unwrap();
    assert_eq!(
        store.load().unwrap().unwrap().schema_version,
        FILE_EDIT_STATE_SCHEMA_VERSION
    );
    std::fs::write(state.path().join("rest-state.json"), b"{").unwrap();
    assert_eq!(
        store
            .load_recovering()
            .unwrap()
            .state
            .unwrap()
            .schema_version,
        FILE_EDIT_STATE_SCHEMA_VERSION
    );
}

#[tokio::test]
async fn rest_write_setting_round_trip_is_versioned_atomic_and_readonly_denied() {
    let (_directory, path) = file_fixture();
    let runtime = Arc::new(ReloadableOwsHandler::new_with_catalog(
        Arc::new(NamedOwsHandler("file-write-settings")),
        file_catalog(&path, false),
    ));
    let grants = [Action::Read, Action::Write].map(|action| tastegeo_security::Grant {
        role: "reader".into(),
        action,
        resource: SecuredResource {
            service: "REST".into(),
            workspace: Some("demo".into()),
            layer: Some("datastores".into()),
        },
    });
    let app = router(
        AppState::new(RequestLimits::default())
            .with_security(
                Arc::new(TestAuthenticator),
                Arc::new(Policy::new(grants.to_vec())),
            )
            .with_rest_catalog(runtime.clone()),
    );
    let response = app
        .clone()
        .oneshot(
            Request::get("/rest/workspaces/demo/datastores/file.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let version = response.headers()[catalog_preconditions::VERSION].clone();
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap();
    assert_eq!(body["dataStore"]["connectionParameters"]["writable"], false);
    let update = |value: &str| {
        Request::put("/rest/workspaces/demo/datastores/file.json")
            .header("content-type", "application/json")
            .header(catalog_preconditions::VERSION, version.clone())
            .body(Body::from(value.to_owned()))
            .unwrap()
    };
    let before = runtime.catalog_snapshot().unwrap();
    let bad=app.clone().oneshot(update(r#"{"dataStore":{"name":"file","connectionParameters":{"writable":true,"exposePrimaryKeys":true,"charset":{"string":"UTF-8"}}}}"#)).await.unwrap();
    // Preserve the existing unsupported-setting/type response contract.
    assert_eq!(bad.status(), StatusCode::CONFLICT);
    assert_eq!(runtime.catalog_snapshot().unwrap(), before);
    let response = app
        .clone()
        .oneshot(update(
            r#"{"dataStore":{"name":"file","connectionParameters":{"writable":true}}}"#,
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(runtime.catalog_snapshot().unwrap().1.file_store_options["demo:file"].writable);
    let stale = app
        .clone()
        .oneshot(update(
            r#"{"dataStore":{"name":"file","connectionParameters":{"writable":false}}}"#,
        ))
        .await
        .unwrap();
    assert_eq!(stale.status(), StatusCode::PRECONDITION_FAILED);
    let denied = router(
        AppState::new(RequestLimits::default())
            .with_security(
                Arc::new(TestAuthenticator),
                Arc::new(Policy::new(vec![grants[0].clone()])),
            )
            .with_rest_catalog(runtime.clone()),
    );
    let current = runtime.catalog_snapshot().unwrap();
    let response = denied
        .oneshot(
            Request::put("/rest/workspaces/demo/datastores/file.json")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"dataStore":{"name":"file","connectionParameters":{"writable":false}}}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(runtime.catalog_snapshot().unwrap(), current);
    clear_consent_via_xml(app, runtime, &path).await;
}

async fn clear_consent_via_xml(
    app: Router,
    runtime: Arc<ReloadableOwsHandler>,
    path: &std::path::Path,
) {
    let response = app
        .clone()
        .oneshot(
            Request::get("/rest/workspaces/demo/datastores/file.xml")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let version = response.headers()[catalog_preconditions::VERSION].clone();
    let xml = String::from_utf8(
        to_bytes(response.into_body(), 65536)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(xml.contains("<writable>true</writable>"));
    assert!(!xml.contains(path.to_str().unwrap()));
    let response=app.oneshot(Request::put("/rest/workspaces/demo/datastores/file.xml").header("content-type","application/xml").header(catalog_preconditions::VERSION,version)
        .body(Body::from("<dataStore><name>file</name><connectionParameters><writable>false</writable></connectionParameters></dataStore>")).unwrap()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        !runtime
            .catalog_snapshot()
            .unwrap()
            .1
            .file_store_options
            .get("demo:file")
            .is_some_and(|options| options.writable)
    );
}
#[test]
fn explicit_file_preparation_retries_without_rotating_or_repairing_fences() {
    let (_directory, path) = file_fixture();
    file_preparation::prepare_existing(&path, FILE_GENERATION).unwrap();
    let prepared = std::fs::read(&path).unwrap();
    file_preparation::prepare_existing(&path, FILE_GENERATION).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), prepared);
    assert!(
        file_preparation::prepare_existing(&path, "1d6e8c6c-8681-4bf4-a78d-099900000001").is_err()
    );
    assert_eq!(std::fs::read(&path).unwrap(), prepared);
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection
        .execute("UPDATE tastegeo_edit_control SET phase='maintenance'", [])
        .unwrap();
    drop(connection);
    // Existing maintenance state must survive a preparation retry unchanged.
    let maintained = std::fs::read(&path).unwrap();
    let _ = file_preparation::prepare_existing(&path, FILE_GENERATION);
    assert_eq!(std::fs::read(&path).unwrap(), maintained);
    let connection = rusqlite::Connection::open(&path).unwrap();
    let phase: String = connection
        .query_row("SELECT phase FROM tastegeo_edit_control", [], |r| r.get(0))
        .unwrap();
    assert_eq!(phase, "maintenance");
    connection
        .execute("DELETE FROM tastegeo_edit_control", [])
        .unwrap();
    drop(connection);
    let corrupt = std::fs::read(&path).unwrap();
    assert!(file_preparation::prepare_existing(&path, FILE_GENERATION).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), corrupt);
}

#[tokio::test]
async fn file_preparation_requires_operator_rights_and_an_explicit_catalog_version() {
    let (_directory, path) = file_fixture();
    let initial = std::fs::read(&path).unwrap();
    for (allowed, expected) in [
        (false, StatusCode::FORBIDDEN),
        (true, StatusCode::PRECONDITION_REQUIRED),
    ] {
        let grants = if allowed {
            vec![tastegeo_security::Grant {
                role: "reader".into(),
                action: Action::Administer,
                resource: SecuredResource {
                    service: "REST".into(),
                    workspace: Some("demo".into()),
                    layer: Some("datastores".into()),
                },
            }]
        } else {
            vec![]
        };
        let runtime = Arc::new(ReloadableOwsHandler::new_with_catalog(
            Arc::new(NamedOwsHandler("prepare-file")),
            file_catalog(&path, false),
        ));
        let app = router(
            AppState::new(RequestLimits::default())
                .with_security(Arc::new(TestAuthenticator), Arc::new(Policy::new(grants)))
                .with_rest_catalog(runtime),
        );
        let response = app
            .oneshot(
                Request::post("/rest/workspaces/demo/datastores/file/edit-preparation.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
        assert_eq!(std::fs::read(&path).unwrap(), initial);
    }
}

#[tokio::test]
async fn servers_of_a_cluster_serve_writable_files_without_opening_them_for_edits() {
    let (_directory, path) = file_fixture();
    let before = std::fs::read(&path).unwrap();
    for (read_only_files, issues) in [(false, 1), (true, 0)] {
        let bootstrap = bootstrap_ows_from_catalog_with_runtime_backends(
            file_catalog(&path, true),
            "https://example.invalid/ows".into(),
            &OwsBootstrapLimits {
                read_only_files,
                ..OwsBootstrapLimits::default()
            },
            None,
            None,
            None,
        )
        .await
        .unwrap();
        // Opening the file for edits fails here: it was not prepared for them.
        assert_eq!(bootstrap.store_issues.len(), issues);
    }
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[tokio::test]
async fn layers_return_when_their_store_answers_again() {
    let (directory, path) = file_fixture();
    let away = path.with_extension("away");
    std::fs::rename(&path, &away).unwrap();
    let limits = OwsBootstrapLimits::default();
    let online = "https://example.invalid/ows".to_owned();
    let bootstrap = bootstrap_ows_from_catalog_with_runtime_backends(
        file_catalog(&path, false),
        online.clone(),
        &limits,
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let state_dir = tempfile::tempdir().unwrap();
    let store = durable_store(state_dir.path(), directory.path(), 1024 * 1024);
    store
        .save(&DurableRestState::new(file_catalog(&path, false)))
        .unwrap();
    assert!(!bootstrap.catalog.layers.contains_key("demo:roads"));
    let handler = || {
        ReloadableOwsHandler::new_with_catalog(
            bootstrap.handler.clone(),
            bootstrap.configured.clone(),
        )
    };
    // Without saved state, what the server started from still names the layers.
    for runtime in [handler().with_durable_store(store), handler()] {
        let runtime = Arc::new(runtime);
        let state = AppState::new(RequestLimits::default())
            .with_ows_handler(runtime.clone())
            .with_rest_catalog(runtime.clone())
            .with_catalog_rebuilder(Arc::new(CatalogRebuilder::new(
                online.clone(),
                limits,
            )));
        assert_eq!(runtime.unavailable_stores().len(), 1);
        assert_eq!(reopen_unavailable_stores(&state).await, Some(false));
        let generation = runtime.catalog_snapshot().unwrap().0;

        std::fs::rename(&away, &path).unwrap();
        assert_eq!(reopen_unavailable_stores(&state).await, Some(true));
        assert_eq!(runtime.catalog_snapshot().unwrap().0, generation + 1);
        assert!(runtime.unavailable_stores().is_empty());
        assert_eq!(reopen_unavailable_stores(&state).await, None);
        if let Some(store) = runtime.durable_store() {
            // The shared state is as it was: nothing for the other servers to apply.
            assert_eq!(store.load_newer().unwrap(), None);
        }
        drop(state);
        drop(runtime);
        std::fs::rename(&path, &away).unwrap();
    }
}
