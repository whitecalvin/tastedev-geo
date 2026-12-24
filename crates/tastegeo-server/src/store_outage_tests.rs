//! What requests get while the database of a store is away.

use super::*;
use axum::body::{Body, to_bytes};
use tower::ServiceExt as _;

/// Serves nothing; `away` are the stores it could not open, `open` what it had open before.
struct Handler {
    error: OgcException,
    away: std::collections::BTreeSet<String>,
    open: Option<(tastegeo_catalog::Catalog, VectorStores)>,
}

#[async_trait]
impl OwsHandler for Handler {
    async fn handle(
        &self,
        _context: &RequestContext,
        _body: &[u8],
        _principal: Option<&Principal>,
    ) -> Result<OwsServiceResponse, OgcException> {
        Err(self.error.clone())
    }

    fn disconnected_stores(&self) -> std::collections::BTreeSet<String> {
        self.away.clone()
    }

    fn open_stores(&self) -> Option<(&tastegeo_catalog::Catalog, &VectorStores)> {
        self.open
            .as_ref()
            .map(|(catalog, stores)| (catalog, stores))
    }
}

fn handler(error: OgcException) -> Handler {
    Handler {
        error,
        away: std::collections::BTreeSet::new(),
        open: None,
    }
}

fn catalog() -> tastegeo_catalog::Catalog {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/sample-data");
    tastegeo_catalog::import_geoserver_data_dir(&root, 1024 * 1024)
        .unwrap()
        .catalog
}

async fn get(app: &Router, uri: &str) -> (StatusCode, Option<String>, String) {
    let response = app
        .clone()
        .oneshot(axum::http::Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let wait = response
        .headers()
        .get("retry-after")
        .map(|value| value.to_str().unwrap().to_owned());
    let status = response.status();
    let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (status, wait, String::from_utf8(body.to_vec()).unwrap())
}

#[tokio::test]
async fn every_service_answers_503_while_a_store_is_away() {
    let (authenticator, policy) = anonymous_read_security();
    let app = router(
        AppState::new(RequestLimits::default())
            .with_security(authenticator, policy)
            .with_ows_handler(Arc::new(handler(
                tastegeo_wms::WmsError::StoreUnavailable.to_ogc_exception(),
            ))),
    );
    let map = "/wms?SERVICE=WMS&REQUEST=GetMap&LAYERS=a&STYLES=&BBOX=0,0,1,1&WIDTH=9&HEIGHT=9&FORMAT=image/png";
    for uri in [
        format!("{map}&VERSION=1.3.0&CRS=EPSG:4326"),
        format!("{map}&VERSION=1.1.1&SRS=EPSG:4326"),
        format!("{map}&VERSION=1.3.0&CRS=EPSG:4326&EXCEPTIONS=application/json"),
        "/wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=1.0.0&TYPENAME=a".to_owned(),
        "/wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=1.1.0&TYPENAME=a".to_owned(),
        "/wfs?SERVICE=WFS&REQUEST=GetFeature&VERSION=2.0.0&TYPENAMES=a".to_owned(),
        "/gwc/service/wmts?SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=a&STYLE=&FORMAT=image/png&TILEMATRIXSET=EPSG:4326&TILEMATRIX=EPSG:4326:0&TILEROW=0&TILECOL=0".to_owned(),
        "/wcs?SERVICE=WCS&REQUEST=GetCoverage&VERSION=2.0.1&COVERAGEID=a".to_owned(),
    ] {
        let (status, wait, body) = get(&app, &uri).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{uri}: {body}");
        assert_eq!(wait.as_deref(), Some("5"), "{uri}");
        assert!(body.contains("unavailable for now"), "{uri}: {body}");
    }
}

#[tokio::test]
async fn a_layer_whose_store_never_answered_is_away_not_missing() {
    let catalog = catalog();
    let store = catalog.resources["sf:bugsites"].store.clone();
    let mut inner = handler(OgcException {
        code: "LayerNotDefined",
        locator: None,
        message: "no such layer".to_owned(),
    });
    inner.away.insert(store);
    let runtime = Arc::new(ReloadableOwsHandler::new_with_catalog(
        Arc::new(inner),
        catalog,
    ));
    let app = |security: (Arc<dyn Authenticator>, Arc<Policy>)| {
        router(
            AppState::new(RequestLimits::default())
                .with_security(security.0, security.1)
                .with_ows_handler(runtime.clone())
                .with_rest_catalog(runtime.clone()),
        )
    };
    let map = |layer: &str| {
        format!(
            "/wms?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS={layer}&STYLES=&CRS=EPSG:4326&BBOX=0,0,1,1&WIDTH=9&HEIGHT=9&FORMAT=image/png"
        )
    };
    let open = app(anonymous_read_security());
    let (status, _, body) = get(&open, &map("sf:bugsites")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    for other in ["sf:none", "topp:states"] {
        let (status, _, body) = get(&open, &map(other)).await;
        assert_eq!(status, StatusCode::OK, "{other}");
        assert!(body.contains("LayerNotDefined"), "{other}: {body}");
    }
    // Who may not read the layer does not learn that it exists.
    let closed = app((
        Arc::new(PublicReadAuthenticator),
        Arc::new(Policy::new(Vec::new())),
    ));
    let (status, _, body) = get(&closed, &map("sf:bugsites")).await;
    assert_ne!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
}

#[tokio::test]
async fn open_stores_serve_on_only_while_defined_as_before() {
    let before = catalog();
    let name = before.resources["sf:bugsites"].store.clone();
    let opened = assemble_vector_stores(&before).await.unwrap();
    let mut previous = handler(tastegeo_wms::WmsError::StoreUnavailable.to_ogc_exception());
    previous.open = Some((before.clone(), opened.vector_stores.clone()));
    let kept = |source: &tastegeo_catalog::Catalog, code: &'static str| {
        let mut assembly = StoreAssembly {
            issues: vec![StoreAssemblyIssue {
                store: name.clone(),
                code,
            }],
            ..StoreAssembly::default()
        };
        let kept = keep_open_stores(source, &mut assembly, Some(&previous));
        assert_eq!(kept.contains(&name), assembly.serves(&name));
        assert_eq!(assembly.issues.len(), 1, "it is opened again later");
        kept.contains(&name)
    };
    assert!(kept(&before, POSTGIS_DISCONNECTED));
    // The database answered: the table is gone.
    assert!(!kept(&before, "postgis-relation-unavailable"));
    let mut moved = before.clone();
    moved.resources.get_mut("sf:bugsites").unwrap().native_name = Some("elsewhere".to_owned());
    assert!(!kept(&moved, POSTGIS_DISCONNECTED));
    let mut redefined = before.clone();
    redefined.stores.get_mut(&name).unwrap().native_schema = Some("other".to_owned());
    assert!(!kept(&redefined, POSTGIS_DISCONNECTED));
}
