//! Catalog metadata visibility is independent from the right to read or modify data.
use super::{
    Action, AppState, IntoResponse, OgcException, Principal, RequestContext, Response, StatusCode,
    ows_exception_response,
};
use tastegeo_security::{CatalogMode, LayerRuleMode};

pub(super) async fn global_layers(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::OriginalUri(uri): axum::extract::OriginalUri,
    headers: http::HeaderMap,
) -> Response {
    let principal = match super::authorize_rest_collection(&state, &headers, Action::Read, "layers")
    {
        Ok(principal) => principal,
        Err(denial) => return super::rest_denial(&state, &headers, Action::Read, denial),
    };
    let Some((generation, catalog)) = state
        .rest_catalog
        .as_ref()
        .and_then(|runtime| runtime.catalog_snapshot())
    else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let names: Vec<_> = catalog.layers.keys().cloned().collect();
    let mut response = match super::rest_representation_from_path(uri.path()) {
        Some(super::RestRepresentation::Json) => super::bounded_json(
            &serde_json::json!({
                "layers": { "layer": names.iter().map(|name| serde_json::json!({
                    "name": name, "href": format!("/rest/layers/{name}.json")
                })).collect::<Vec<_>>() }
            }),
            state.limits.max_output_bytes,
        ),
        Some(super::RestRepresentation::Xml) => super::rest_xml_response(
            tastegeo_rest_api::layer_list_xml(names, state.limits.max_output_bytes),
        ),
        None => return StatusCode::NOT_FOUND.into_response(),
    };
    if let Ok(value) = generation.to_string().parse() {
        response.headers_mut().insert("x-catalog-generation", value);
    }
    super::emit_rest_success(
        &state,
        &headers,
        &principal,
        Action::Read,
        "global-layer-list",
    );
    response
}

pub(super) async fn global_layer(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    headers: http::HeaderMap,
) -> Response {
    if let Err(denial) = super::authorize_rest_collection(&state, &headers, Action::Read, "layers")
    {
        return super::rest_denial(&state, &headers, Action::Read, denial);
    }
    let Some((local, _)) = super::rest_resource_name(&name) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Some((workspace, resource)) = local.split_once(':') {
        let suffix = &name[local.len()..];
        return super::rest_layer(
            axum::extract::State(state),
            axum::extract::Path((workspace.to_owned(), format!("{resource}{suffix}"))),
            headers,
        )
        .await;
    }
    let Some((_, catalog)) = state
        .rest_catalog
        .as_ref()
        .and_then(|runtime| runtime.catalog_snapshot())
    else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let matches: Vec<_> = catalog
        .layers
        .keys()
        .filter(|key| key.rsplit_once(':').is_some_and(|(_, item)| item == local))
        .collect();
    if matches.len() > 1 {
        return StatusCode::CONFLICT.into_response();
    }
    let Some((workspace, resource)) = matches.first().and_then(|name| name.split_once(':')) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let suffix = &name[local.len()..];
    super::rest_layer(
        axum::extract::State(state),
        axum::extract::Path((workspace.to_owned(), format!("{resource}{suffix}"))),
        headers,
    )
    .await
}

// Global writes use the existing workspace mutation path, including durable
// publication, recovery maintenance, authorization and optimistic concurrency.
// Resolve unqualified names only when unique; never pick an arbitrary workspace.
fn global_write_target(
    state: &AppState,
    name: &str,
    headers: &http::HeaderMap,
) -> Result<(String, String), Box<Response>> {
    // GeoServer also accepts extensionless mutation paths. Content-Type selects
    // the input representation; an explicit suffix retains its existing checks.
    let (local, suffix) = super::rest_resource_name(name).map_or_else(
        || {
            let media = headers
                .get("content-type")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.split(';').next())
                .map(str::trim);
            let xml = media.is_some_and(|value| {
                value.eq_ignore_ascii_case("application/xml")
                    || value.eq_ignore_ascii_case("text/xml")
            });
            (name, if xml { ".xml" } else { ".json" })
        },
        |(local, _)| (local, &name[local.len()..]),
    );
    let qualified = local.split_once(':');
    let authorization = if let Some((workspace, _)) = qualified {
        super::authorize_rest_workspace_collection(
            state,
            headers,
            Action::Write,
            workspace,
            "layers",
        )
    } else {
        super::authorize_rest_collection(state, headers, Action::Write, "layers")
    };
    if let Err(denial) = authorization {
        return Err(Box::new(super::rest_denial(
            state,
            headers,
            Action::Write,
            denial,
        )));
    }
    if let Some((workspace, resource)) = local.split_once(':') {
        return Ok((workspace.to_owned(), format!("{resource}{suffix}")));
    }
    let Some((_, catalog)) = state
        .rest_catalog
        .as_ref()
        .and_then(|runtime| runtime.catalog_snapshot())
    else {
        return Err(Box::new(StatusCode::SERVICE_UNAVAILABLE.into_response()));
    };
    let mut matches = catalog.layers.keys().filter_map(|key| {
        key.rsplit_once(':')
            .filter(|(_, resource)| *resource == local)
    });
    let Some((workspace, resource)) = matches.next() else {
        return Err(Box::new(StatusCode::NOT_FOUND.into_response()));
    };
    if matches.next().is_some() {
        return Err(Box::new(StatusCode::CONFLICT.into_response()));
    }
    Ok((workspace.to_owned(), format!("{resource}{suffix}")))
}

pub(super) async fn update_global_layer(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    headers: http::HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    Box::pin(super::catalog_preconditions::pin_current(&state, async {
        let target = match global_write_target(&state, &name, &headers) {
            Ok(target) => target,
            Err(response) => return *response,
        };
        super::rest_update_layer(
            axum::extract::State(state.clone()),
            axum::extract::Path(target),
            headers,
            body,
        )
        .await
    }))
    .await
}

pub(super) async fn delete_global_layer(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    query: axum::extract::RawQuery,
    headers: http::HeaderMap,
) -> Response {
    Box::pin(super::catalog_preconditions::pin_current(&state, async {
        let target = match global_write_target(&state, &name, &headers) {
            Ok(target) => target,
            Err(response) => return *response,
        };
        super::rest_delete_layer(
            axum::extract::State(state.clone()),
            axum::extract::Path(target),
            query,
            headers,
        )
        .await
    }))
    .await
}

pub(super) fn layer_denial(
    state: &AppState,
    context: &RequestContext,
    principal: Option<&Principal>,
    action: Action,
    names: &[(Option<String>, String)],
) -> Option<Response> {
    let runtime = state.rest_catalog.as_ref()?;
    let requested = if action == Action::Write {
        LayerRuleMode::Write
    } else {
        LayerRuleMode::Read
    };
    if runtime.layer_rules_permit(principal, names, requested) {
        return None;
    }
    let mode = runtime.security_directory().catalog_mode;
    if action == Action::Read && mode == CatalogMode::Challenge && metadata_request(context) {
        return None;
    }
    if mode == CatalogMode::Hide
        && let Some((workspace, layer)) = names.iter().find(|name| {
            !runtime.layer_rules_permit(principal, std::slice::from_ref(name), LayerRuleMode::Read)
        })
    {
        let name = workspace
            .as_ref()
            .map_or_else(|| layer.clone(), |ws| format!("{ws}:{layer}"));
        return Some(hidden_response(state, context, &name));
    }
    let anonymous =
        principal.is_none_or(|p| p.subject == "anonymous" && p.roles.contains("anonymous-reader"));
    Some(if anonymous && mode != CatalogMode::Hide {
        (
            StatusCode::UNAUTHORIZED,
            [("www-authenticate", "Basic realm=\"GeoServer Realm\"")],
            "request denied",
        )
            .into_response()
    } else {
        (StatusCode::FORBIDDEN, "request denied").into_response()
    })
}

fn metadata_request(context: &RequestContext) -> bool {
    [
        "DescribeFeatureType",
        "DescribeCoverage",
        "GetLegendGraphic",
    ]
    .iter()
    .any(|operation| context.operation.eq_ignore_ascii_case(operation))
}

fn hidden_response(state: &AppState, context: &RequestContext, name: &str) -> Response {
    use tastegeo_ogc_common::Service;
    if context.service == Service::Wms && context.operation.eq_ignore_ascii_case("GetLegendGraphic")
    {
        // GeoServer's hidden-layer legend fails with an unclassified WMS exception.
        // It is HTTP 200 XML, never a successful image of the hidden layer.
        let xml = OgcException {
            code: "",
            locator: None,
            message: format!("{name} layer does not exist."),
        }
        .to_wms_xml(
            &context
                .version
                .map_or_else(|| "1.3.0".to_owned(), |v| v.to_string()),
        )
        .replace(" code=\"\"", "");
        return super::bounded_xml(
            StatusCode::OK,
            xml,
            state.limits.max_output_bytes,
            "application/vnd.ogc.se_xml",
        );
    }
    let (code, locator) = match context.service {
        Service::Wms => ("LayerNotDefined", "layers"),
        Service::Wfs
            if context
                .operation
                .eq_ignore_ascii_case("DescribeFeatureType") =>
        {
            ("InvalidParameterValue", "DescribeFeatureType")
        }
        Service::Wfs => ("InvalidParameterValue", "typeName"),
        Service::Wmts => ("InvalidParameterValue", "LAYER"),
        Service::Wcs => ("NoSuchCoverage", "coverageId"),
    };
    ows_exception_response(
        context,
        &OgcException {
            code,
            locator: Some(locator.to_owned()),
            message: format!("Unknown layer: {name}"),
        },
        state.limits.max_output_bytes,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AnonymousAuthenticator, AuthenticationError, Authenticator, DurableRestState,
        DurableRestStateStore, OwsHandler, OwsServiceResponse, Policy, ReloadableOwsHandler,
        RequestLimits, SecuredResource, filter_capabilities_for,
    };
    use async_trait::async_trait;
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Arc;
    use tower::ServiceExt as _;

    struct RestActor;
    impl Authenticator for RestActor {
        fn authenticate(
            &self,
            headers: &http::HeaderMap,
        ) -> Result<Option<Principal>, AuthenticationError> {
            Ok(headers
                .get("x-test-role")
                .and_then(|v| v.to_str().ok())
                .map(|role| Principal::authenticated("fixture", BTreeSet::from([role.to_owned()]))))
        }
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn catalog_visibility_global_rest_reads_are_guarded_and_qualified() {
        let mut catalog = tastegeo_catalog::Catalog::default();
        for ws in ["ne", "sf"] {
            catalog
                .workspaces
                .insert(ws.into(), tastegeo_catalog::Workspace { name: ws.into() });
            catalog.layers.insert(
                format!("{ws}:countries"),
                tastegeo_catalog::Layer {
                    name: "countries".into(),
                    resource: format!("{ws}:countries"),
                    default_style: None,
                    queryable: true,
                },
            );
        }
        let runtime = Arc::new(ReloadableOwsHandler::new_with_catalog(
            Arc::new(Metadata),
            catalog,
        ));
        let app = crate::router(
            AppState::new(RequestLimits::default())
                .with_rest_catalog(runtime)
                .with_security(
                    Arc::new(RestActor),
                    Arc::new(Policy::new(vec![tastegeo_security::Grant {
                        role: "administrator".into(),
                        action: Action::Read,
                        resource: SecuredResource {
                            service: "REST".into(),
                            workspace: None,
                            layer: Some("layers".into()),
                        },
                    }])),
                ),
        );
        for (role, status) in [
            (None, StatusCode::UNAUTHORIZED),
            (Some("reader"), StatusCode::FORBIDDEN),
        ] {
            for path in [
                "/rest/layers.json",
                "/rest/layers/ne:countries.json",
                "/rest/layers/missing.json",
            ] {
                let mut request = http::Request::get(path);
                if let Some(role) = role {
                    request = request.header("x-test-role", role);
                }
                let response = app
                    .clone()
                    .oneshot(request.body(axum::body::Body::empty()).unwrap())
                    .await
                    .unwrap();
                assert_eq!(response.status(), status);
            }
        }
        for (path, status) in [
            ("/rest/layers.json", StatusCode::OK),
            ("/rest/layers.xml", StatusCode::OK),
            ("/rest/layers/ne:countries.json", StatusCode::OK),
            ("/rest/layers/sf:countries.xml", StatusCode::OK),
            ("/rest/layers/countries.json", StatusCode::CONFLICT),
            ("/rest/layers/missing.json", StatusCode::NOT_FOUND),
        ] {
            let response = app
                .clone()
                .oneshot(
                    http::Request::get(path)
                        .header("x-test-role", "administrator")
                        .body(axum::body::Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), status, "{path}");
            if path == "/rest/layers.json" {
                let body = axum::body::to_bytes(response.into_body(), 8192)
                    .await
                    .unwrap();
                let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
                assert_eq!(value["layers"]["layer"][0]["name"], "ne:countries");
                assert_eq!(
                    value["layers"]["layer"][0]["href"],
                    "/rest/layers/ne:countries.json"
                );
            }
        }
    }

    struct Metadata;
    #[async_trait]
    impl OwsHandler for Metadata {
        async fn handle(
            &self,
            _: &RequestContext,
            _: &[u8],
            _: Option<&Principal>,
        ) -> Result<OwsServiceResponse, OgcException> {
            unreachable!("decision tests must not access the backend")
        }
    }

    fn fixture(mode: CatalogMode) -> (AppState, Arc<ReloadableOwsHandler>) {
        let directory = tastegeo_security::SecurityDirectory {
            catalog_mode: mode,
            ..tastegeo_security::SecurityDirectory::default()
        };
        let rules = tastegeo_security::LayerRules::from_map(&BTreeMap::from([
            ("ne.countries.r".into(), "ROLE_PRIVATE".into()),
            ("ne.roads.r".into(), "*".into()),
            ("ne.roads.w".into(), "ROLE_PRIVATE".into()),
        ]))
        .unwrap();
        let runtime = Arc::new(
            ReloadableOwsHandler::new_with_catalog(
                Arc::new(Metadata),
                tastegeo_catalog::Catalog::default(),
            )
            .with_security_directory(directory)
            .with_layer_rules(rules),
        );
        let grants =
            ["reader", "anonymous-reader", "administrator"].map(|role| tastegeo_security::Grant {
                role: role.to_owned(),
                action: Action::Read,
                resource: SecuredResource {
                    service: "WMS".to_owned(),
                    workspace: None,
                    layer: None,
                },
            });
        (
            AppState::new(RequestLimits::default())
                .with_rest_catalog(runtime.clone())
                .with_security(
                    Arc::new(AnonymousAuthenticator),
                    Arc::new(Policy::new(grants.to_vec())),
                ),
            runtime,
        )
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)]
    async fn catalog_visibility_distinguishes_metadata_data_and_readonly_writes() {
        let describe = RequestContext::from_query(
            "mode-test".into(),
            b"SERVICE=WFS&VERSION=2.0.0&REQUEST=DescribeFeatureType&TYPENAMES=ne:countries",
        )
        .unwrap();
        let features = RequestContext::from_query(
            "mode-test".into(),
            b"SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=ne:countries",
        )
        .unwrap();
        let anonymous =
            Principal::authenticated("anonymous", BTreeSet::from(["anonymous-reader".into()]));
        // Real signed-in directory principals also inherit anonymous-reader; they are not anonymous.
        let reader = Principal::authenticated(
            "user",
            BTreeSet::from(["reader".into(), "anonymous-reader".into()]),
        );
        let names = vec![(Some("ne".to_owned()), "countries".to_owned())];
        for mode in [
            CatalogMode::Hide,
            CatalogMode::Challenge,
            CatalogMode::Mixed,
        ] {
            let (state, _) = fixture(mode);
            for (principal, challenge_status) in [
                (&anonymous, StatusCode::UNAUTHORIZED),
                (&reader, StatusCode::FORBIDDEN),
            ] {
                let response =
                    layer_denial(&state, &describe, Some(principal), Action::Read, &names);
                if mode == CatalogMode::Challenge {
                    assert!(response.is_none());
                } else {
                    let response = response.unwrap();
                    let status = response.status();
                    if mode == CatalogMode::Hide {
                        let body = axum::body::to_bytes(response.into_body(), 8192)
                            .await
                            .unwrap();
                        assert!(
                            String::from_utf8_lossy(&body)
                                .contains("locator=\"DescribeFeatureType\"")
                        );
                    }
                    assert_eq!(
                        status,
                        if mode == CatalogMode::Hide {
                            StatusCode::BAD_REQUEST
                        } else {
                            challenge_status
                        }
                    );
                }
                let response =
                    layer_denial(&state, &features, Some(principal), Action::Read, &names).unwrap();
                assert_eq!(
                    response.status(),
                    if mode == CatalogMode::Hide {
                        StatusCode::BAD_REQUEST
                    } else {
                        challenge_status
                    }
                );
                assert_eq!(
                    response.headers().contains_key("www-authenticate"),
                    mode != CatalogMode::Hide && challenge_status == StatusCode::UNAUTHORIZED
                );
                let legend = RequestContext::from_query(
                    "mode-legend-test".into(),
                    b"SERVICE=WMS&VERSION=1.3.0&REQUEST=GetLegendGraphic&LAYER=ne:countries",
                )
                .unwrap();
                let response = layer_denial(&state, &legend, Some(principal), Action::Read, &names);
                if mode == CatalogMode::Challenge {
                    assert!(response.is_none());
                } else if mode == CatalogMode::Hide {
                    let response = response.unwrap();
                    assert_eq!(response.status(), StatusCode::OK);
                    let body = axum::body::to_bytes(response.into_body(), 8192)
                        .await
                        .unwrap();
                    let text = String::from_utf8_lossy(&body);
                    assert!(text.contains("<ServiceException>"));
                    assert!(text.contains("ne:countries layer does not exist."));
                } else {
                    assert_eq!(response.unwrap().status(), challenge_status);
                }
            }
            let administrator =
                Principal::authenticated("admin", BTreeSet::from(["administrator".into()]));
            assert!(
                layer_denial(
                    &state,
                    &features,
                    Some(&administrator),
                    Action::Read,
                    &names
                )
                .is_none()
            );
            let roads = vec![(Some("ne".to_owned()), "roads".to_owned())];
            assert_eq!(
                layer_denial(&state, &features, Some(&reader), Action::Write, &roads)
                    .unwrap()
                    .status(),
                StatusCode::FORBIDDEN
            );
        }
    }

    #[test]
    fn catalog_visibility_filters_lists_but_challenge_exposes_metadata() {
        let context =
            RequestContext::from_query("list-test".into(), b"SERVICE=WMS&REQUEST=GetCapabilities")
                .unwrap();
        let xml = b"<WMS_Capabilities><Capability><Layer><Layer><Name>ne:countries</Name></Layer><Layer><Name>ne:roads</Name></Layer></Layer></Capability></WMS_Capabilities>";
        let reader = Principal::authenticated("user", BTreeSet::from(["reader".into()]));
        for mode in [
            CatalogMode::Hide,
            CatalogMode::Challenge,
            CatalogMode::Mixed,
        ] {
            let (state, _) = fixture(mode);
            let body = String::from_utf8(filter_capabilities_for(
                &state,
                &context,
                Some(&reader),
                xml.to_vec(),
            ))
            .unwrap();
            assert_eq!(
                body.contains("ne:countries"),
                mode == CatalogMode::Challenge
            );
            assert!(body.contains("ne:roads"));
        }
    }

    #[test]
    fn catalog_visibility_failed_persistence_keeps_current_mode_and_old_state_reads_as_challenge() {
        let (state, _) = fixture(CatalogMode::Hide);
        let source = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        let store =
            DurableRestStateStore::new(folder.path().join("state.json"), source.path(), 1).unwrap();
        let runtime = ReloadableOwsHandler::new_with_catalog(
            Arc::new(Metadata),
            tastegeo_catalog::Catalog::default(),
        )
        .with_durable_store(store);
        let mut changed = runtime.security_directory();
        changed.catalog_mode = CatalogMode::Mixed;
        assert!(runtime.replace_security_directory(changed).is_err());
        assert_eq!(runtime.security_directory().catalog_mode, CatalogMode::Hide);
        let mut legacy =
            serde_json::to_value(DurableRestState::new(tastegeo_catalog::Catalog::default()))
                .unwrap();
        legacy.as_object_mut().unwrap().remove("security");
        let decoded: DurableRestState = serde_json::from_value(legacy).unwrap();
        assert_eq!(decoded.security.catalog_mode, CatalogMode::Challenge);
        assert_eq!(
            state
                .rest_catalog
                .unwrap()
                .security_directory()
                .catalog_mode,
            CatalogMode::Hide
        );
    }
}
