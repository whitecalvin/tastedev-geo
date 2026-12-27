//! What requests get while the database of a store is away.

use super::*;
use axum::body::{Body, to_bytes};
use tower::ServiceExt as _;

/// Serves nothing; `away` are the stores it could not open, `open` what it had open before.
struct Handler {
    error: OgcException,
    away: std::collections::BTreeSet<String>,
    open: Option<(tastegeo_catalog::Catalog, StoreAssembly)>,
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

    fn unavailable_stores(&self) -> std::collections::BTreeSet<String> {
        self.away.clone()
    }

    fn open_stores(&self) -> Option<OpenStores<'_>> {
        self.open.as_ref().map(|(catalog, stores)| OpenStores {
            catalog,
            vector: &stores.vector_stores,
            raster: &stores.raster_stores,
            outbound_metrics: &stores.outbound_metrics,
            unreadable: &stores.unreadable_resources,
        })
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
    previous.open = Some((before.clone(), opened));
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
    let mut more = before.clone();
    let mut unreadable = more.resources["sf:bugsites"].clone();
    unreadable.name = "sf:keyless".to_owned();
    more.resources.insert(unreadable.name.clone(), unreadable);
    assert!(!kept(&more, POSTGIS_DISCONNECTED));
    // The database answered: the table is gone.
    assert!(!kept(&before, "postgis-relation-unavailable"));
    let mut moved = before.clone();
    moved.resources.get_mut("sf:bugsites").unwrap().native_name = Some("elsewhere".to_owned());
    assert!(!kept(&moved, POSTGIS_DISCONNECTED));
    let mut redefined = before.clone();
    redefined.stores.get_mut(&name).unwrap().native_schema = Some("other".to_owned());
    assert!(!kept(&redefined, POSTGIS_DISCONNECTED));
    // A table the open store could not read does not count as a change, and stays left out.
    let open = &mut previous.open.as_mut().unwrap().1;
    open.unreadable_resources.insert("sf:keyless".to_owned());
    let mut assembly = StoreAssembly {
        issues: vec![StoreAssemblyIssue {
            store: name.clone(),
            code: POSTGIS_DISCONNECTED,
        }],
        ..StoreAssembly::default()
    };
    assert!(keep_open_stores(&more, &mut assembly, Some(&previous)).contains(&name));
    let served = active_catalog(&more, &assembly).unwrap();
    assert!(served.layers.contains_key("sf:bugsites"));
    assert!(!served.resources.contains_key("sf:keyless"));
}

/// Describes its layers once, then no longer answers.
struct LostService(std::sync::Mutex<Option<Vec<u8>>>);

#[async_trait]
impl tastegeo_outbound_http::OutboundTransport for LostService {
    async fn resolve(
        &self,
        _: &str,
        _: u16,
    ) -> Result<Vec<std::net::IpAddr>, tastegeo_outbound_http::OutboundHttpError> {
        Ok(vec!["8.8.8.8".parse().unwrap()])
    }

    async fn get(
        &self,
        _: &url::Url,
        _: &str,
        _: std::net::SocketAddr,
        _: tastegeo_outbound_http::OutboundHttpLimits,
        _: Option<&str>,
    ) -> Result<tastegeo_outbound_http::TransportResponse, tastegeo_outbound_http::OutboundHttpError>
    {
        self.0
            .lock()
            .unwrap()
            .take()
            .map(|body| tastegeo_outbound_http::TransportResponse {
                status: 200,
                content_type: Some("text/xml".to_owned()),
                location: None,
                body,
            })
            .ok_or(tastegeo_outbound_http::OutboundHttpError::RequestFailed)
    }
}

/// The samples and a layer of an external map service whose host does not exist.
fn catalog_with_map_service() -> tastegeo_catalog::Catalog {
    let mut catalog = catalog();
    catalog.url_checks.enabled = false;
    catalog.stores.insert(
        "sf:remote".to_owned(),
        tastegeo_catalog::Store {
            name: "sf:remote".to_owned(),
            workspace: "sf".to_owned(),
            endpoint: tastegeo_catalog::StoreEndpoint::ExternalWms {
                capabilities: "https://maps.invalid/wms".to_owned(),
                credential: None,
                discovered_layers: Vec::new(),
                disabled_layers: Vec::new(),
            },
            kind: tastegeo_catalog::StoreKind::Raster,
            native_schema: None,
            expose_primary_keys: None,
        },
    );
    catalog.resources.insert(
        "sf:map".to_owned(),
        tastegeo_catalog::Resource {
            name: "sf:map".to_owned(),
            store: "sf:remote".to_owned(),
            native_crs: Some("EPSG:4326".to_owned()),
            kind: tastegeo_catalog::ResourceKind::Coverage,
            native_name: Some("map".to_owned()),
        },
    );
    catalog.styles.insert(
        "map".to_owned(),
        tastegeo_catalog::Style {
            name: "map".to_owned(),
            title: None,
            abstract_text: None,
            source: r#"<StyledLayerDescriptor version="1.0.0" xmlns="http://www.opengis.net/sld"><NamedLayer><Name>map</Name><UserStyle><FeatureTypeStyle><Rule><RasterSymbolizer/></Rule></FeatureTypeStyle></UserStyle></NamedLayer></StyledLayerDescriptor>"#.to_owned(),
        },
    );
    catalog.layers.insert(
        "sf:map".to_owned(),
        tastegeo_catalog::Layer {
            name: "sf:map".to_owned(),
            resource: "sf:map".to_owned(),
            default_style: Some("map".to_owned()),
            queryable: true,
        },
    );
    catalog
}

async fn activate(
    catalog: &tastegeo_catalog::Catalog,
    previous: Option<&dyn OwsHandler>,
) -> OwsBootstrap {
    let none = std::collections::BTreeSet::new();
    Box::pin(activate_catalog(
        catalog.clone(),
        &std::collections::BTreeMap::new(),
        Vec::new(),
        "http://localhost/ows".to_owned(),
        &OwsBootstrapLimits::default(),
        RuntimeBackends {
            feature_locks: None,
            feature_versions: None,
            tile_cache: None,
        },
        previous.map(|handler| (handler, &none)),
    ))
    .await
    .unwrap()
}

#[tokio::test]
async fn layers_of_an_external_service_that_is_away_stay_listed_and_answer_503() {
    let before = catalog_with_map_service();
    let client = tastegeo_external_services::ExternalServiceClient::new(
        tastegeo_outbound_http::OutboundHttpClient::new(
            tastegeo_security::OutboundEndpointPolicy::new(
                std::collections::BTreeSet::from(["maps.invalid".to_owned()]),
                std::collections::BTreeSet::from([443]),
                false,
            )
            .unwrap(),
            LostService(std::sync::Mutex::new(Some(
                br#"<WMS_Capabilities version="1.3.0"><Capability><Request>
                  <GetMap><Format>image/png</Format></GetMap>
                  <GetFeatureInfo><Format>application/json</Format></GetFeatureInfo></Request>
                  <Layer><Layer queryable="1"><Name>map</Name><Title>Map</Title>
                  <CRS>EPSG:4326</CRS><BoundingBox CRS="EPSG:4326" minx="-90" miny="-180"
                    maxx="90" maxy="180"/></Layer></Layer></Capability></WMS_Capabilities>"#
                    .to_vec(),
            ))),
            tastegeo_outbound_http::OutboundHttpLimits::default(),
        )
        .unwrap(),
    );
    let store = assemble_external_wms_store(
        &client,
        "https://maps.invalid/wms",
        &[&before.resources["sf:map"]],
        Arc::new(|_| true),
    )
    .await
    .unwrap();
    let mut open = StoreAssembly::default();
    open.raster_stores
        .insert("sf:remote".to_owned(), Arc::new(store));
    open.outbound_metrics
        .insert("sf:remote".to_owned(), client.metrics_handle());
    let mut previous = handler(tastegeo_wms::WmsError::StoreUnavailable.to_ogc_exception());
    previous.open = Some((before.clone(), open));

    let kept = activate(&before, Some(&previous)).await;
    assert!(kept.catalog.layers.contains_key("sf:map"));
    assert_eq!(kept.handler.outbound_metrics().len(), 1);
    assert!(kept.handler.disconnected_stores().is_empty());
    assert!(kept.handler.unavailable_stores().contains("sf:remote"));
    let (authenticator, policy) = anonymous_read_security();
    let app = router(
        AppState::new(RequestLimits::default())
            .with_security(authenticator, policy)
            .with_ows_handler(kept.handler),
    );
    let (_, _, body) = get(
        &app,
        "/wcs?SERVICE=WCS&REQUEST=GetCapabilities&VERSION=2.0.1",
    )
    .await;
    assert!(body.contains("sf__map"), "{body}");
    let map = "LAYERS=sf:map&STYLES=&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=9&HEIGHT=9";
    for uri in [
        format!("/wms?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&{map}&FORMAT=image/png"),
        "/wms?SERVICE=WMS&REQUEST=GetMap&VERSION=1.3.0&LAYERS=sf:bugsites,sf:map&STYLES=,&CRS=EPSG:4326&BBOX=0,0,10,10&WIDTH=9&HEIGHT=9&FORMAT=image/png".to_owned(),
        format!("/wms?SERVICE=WMS&REQUEST=GetFeatureInfo&VERSION=1.3.0&{map}&QUERY_LAYERS=sf:map&I=1&J=1&INFO_FORMAT=application/json"),
        "/wcs?SERVICE=WCS&REQUEST=GetCoverage&VERSION=2.0.1&COVERAGEID=sf__map&FORMAT=image/tiff".to_owned(),
        "/gwc/service/wmts?SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=sf:map&STYLE=&FORMAT=image/png&TILEMATRIXSET=EPSG:900913&TILEMATRIX=EPSG:900913:0&TILEROW=0&TILECOL=0".to_owned(),
    ] {
        let (status, _, body) = get(&app, &uri).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{uri}: {body}");
    }

    // The URL checks were tightened: a store opened under the old ones may not go on.
    let mut checked = before.clone();
    checked.url_checks.enabled = true;
    let dropped = activate(&checked, Some(&previous)).await;
    assert!(!dropped.catalog.layers.contains_key("sf:map"));

    let cold = activate(&before, None).await;
    assert!(!cold.catalog.layers.contains_key("sf:map"));
    assert!(cold.configured.layers.contains_key("sf:map"));
    assert!(cold.handler.disconnected_stores().contains("sf:remote"));
}

#[test]
fn a_change_waits_briefly_only_for_external_services_it_leaves_alone() {
    let before = catalog_with_map_service();
    let mut previous = handler(tastegeo_wms::WmsError::StoreUnavailable.to_ogc_exception());
    let none = std::collections::BTreeSet::new();
    let remote = std::collections::BTreeSet::from(["sf:remote".to_owned()]);
    assert_eq!(settled_external_stores(&before, &previous, &none), none);
    previous.open = Some((before.clone(), StoreAssembly::default()));
    assert_eq!(settled_external_stores(&before, &previous, &none), remote);
    assert_eq!(settled_external_stores(&before, &previous, &remote), none);
    let mut moved = before.clone();
    moved.resources.get_mut("sf:map").unwrap().native_name = Some("other".to_owned());
    assert_eq!(settled_external_stores(&moved, &previous, &none), none);
    previous.away = remote.clone();
    assert_eq!(settled_external_stores(&moved, &previous, &none), remote);
}
