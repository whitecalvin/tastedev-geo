use super::*;
use tastegeo_ogc_common::Service;

impl ReloadableOwsHandler {
    pub(super) fn workspace_service_settings(
        &self,
        service: Service,
        workspace: Option<&str>,
        fallback: bool,
    ) -> Option<RuntimeServiceSettings> {
        let active = self
            .active
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(workspace) = workspace {
            let catalog = active.catalog.as_ref()?;
            if !catalog.workspaces.contains_key(workspace) {
                return None;
            }
            if let Some(s) = catalog
                .workspace_services
                .get(workspace)
                .and_then(|m| m.get(&service.to_string()))
            {
                return Some(s.clone());
            }
            if !fallback {
                return None;
            }
        }
        active.handler.service_settings(service)
    }

    fn set_workspace_service(
        &self,
        workspace: &str,
        service: Service,
        settings: Option<RuntimeServiceSettings>,
    ) -> Result<u64, ServiceSettingsError> {
        if service == Service::Wmts {
            return Err(ServiceSettingsError::Unsupported);
        }
        if let Some(s) = &settings {
            let mut checked = s.clone();
            if service == Service::Wfs
                && matches!(
                    checked.service_level.as_deref(),
                    Some("BASIC" | "TRANSACTIONAL" | "COMPLETE")
                )
            {
                checked.service_level = Some("BASIC".to_owned());
            }
            if service == Service::Wfs && checked.max_features == Some(0) {
                checked.max_features = Some(1);
            }
            validate_runtime_service_settings(service, &checked)?;
        }
        let mut active = self
            .active
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut next = active
            .catalog
            .as_ref()
            .ok_or(ServiceSettingsError::Unsupported)?
            .as_ref()
            .clone();
        if !next.workspaces.contains_key(workspace) {
            return Err(ServiceSettingsError::Invalid);
        }
        if let Some(s) = settings {
            next.workspace_services
                .entry(workspace.to_owned())
                .or_default()
                .insert(service.to_string(), s);
        } else if let Some(services) = next.workspace_services.get_mut(workspace) {
            services.remove(&service.to_string());
            if services.is_empty() {
                next.workspace_services.remove(workspace);
            }
        }
        next.validate().map_err(|_| ServiceSettingsError::Invalid)?;
        self.publish_catalog(&mut active, next)
            .map_err(|_| ServiceSettingsError::Invalid)?;
        active.generation += 1;
        Ok(active.generation)
    }
}

fn workspace_from_uri(path: &str) -> Option<String> {
    let (_, remaining) = path.split_once("/workspaces/")?;
    let raw = remaining.split('/').next()?;
    // Decode a path segment without treating a literal plus as a form space.
    form_urlencoded::parse(format!("w={}", raw.replace('+', "%2B")).as_bytes())
        .next()
        .map(|(_, v)| v.into_owned())
}

pub(super) fn settings_for_uri(
    runtime: &ReloadableOwsHandler,
    service: Service,
    path: &str,
    update: bool,
) -> Option<RuntimeServiceSettings> {
    let workspace = workspace_from_uri(path);
    let Some(workspace) = workspace else {
        return runtime.service_settings(service);
    };
    if let Some(settings) = runtime.workspace_service_settings(service, Some(&workspace), false) {
        return Some(settings);
    }
    if !update
        || !runtime
            .catalog_snapshot()
            .is_some_and(|(_, c)| c.workspaces.contains_key(&workspace))
    {
        return None;
    }
    // An absent local ServiceInfo is created from service defaults, never by copying
    // global enabled/disabledVersions. Only execution inherits a missing ServiceInfo.
    Some(RuntimeServiceSettings {
        enabled: false,
        disabled_versions: Vec::new(),
        title: service.to_string(),
        abstract_text: String::new(),
        service_level: None,
        max_features: (service == Service::Wfs).then_some(0),
        feature_bounding: false,
    })
}

pub(super) fn missing_settings_response(path: &str) -> Response {
    if workspace_from_uri(path).is_some() {
        StatusCode::NOT_FOUND
    } else {
        StatusCode::NOT_IMPLEMENTED
    }
    .into_response()
}

pub(super) fn update_for_uri(
    runtime: &ReloadableOwsHandler,
    service: Service,
    path: &str,
    settings: RuntimeServiceSettings,
) -> Result<u64, ServiceSettingsError> {
    if let Some(workspace) = workspace_from_uri(path) {
        runtime.set_workspace_service(&workspace, service, Some(settings))
    } else {
        runtime.update_service_settings(service, settings)
    }
}

pub(super) async fn delete(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Response {
    let service = match uri.path().split('/').nth(3) {
        Some("wms") => Service::Wms,
        Some("wfs") => Service::Wfs,
        Some("wcs") => Service::Wcs,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let collection = format!("{}-settings", service.to_string().to_lowercase());
    let principal = rest_principal!(
        &state,
        &headers,
        Action::Write,
        authorize_rest_collection(&state, &headers, Action::Write, &collection)
    );
    let Some(runtime) = &state.rest_catalog else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let Some(workspace) = workspace_from_uri(uri.path()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !runtime
        .catalog_snapshot()
        .is_some_and(|(_, c)| c.workspaces.contains_key(&workspace))
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    match runtime.set_workspace_service(&workspace, service, None) {
        Ok(generation) => {
            emit_rest_success(
                &state,
                &headers,
                &principal,
                Action::Write,
                "workspace-service-deleted",
            );
            rest_mutation_response(StatusCode::OK, generation)
        }
        Err(_) => StatusCode::BAD_REQUEST.into_response(),
    }
}

pub(super) async fn endpoint(
    State(state): State<AppState>,
    axum::extract::Path(workspace): axum::extract::Path<String>,
    OriginalUri(uri): OriginalUri,
    client_ip: Option<Extension<ResolvedClientIp>>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
    body: axum::body::Bytes,
) -> Response {
    let Some(runtime) = &state.rest_catalog else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if !runtime
        .catalog_snapshot()
        .is_some_and(|(_, c)| c.workspaces.contains_key(&workspace))
    {
        let mut response = bounded_json(
            &serde_json::json!({"type":"about:blank","title":"Not Found","status":404}),
            state.limits.max_output_bytes,
        );
        if response.status() == StatusCode::OK {
            *response.status_mut() = StatusCode::NOT_FOUND;
            response.headers_mut().insert(
                http::header::CONTENT_TYPE,
                http::HeaderValue::from_static("application/problem+json"),
            );
        }
        return response;
    }
    let service = uri.path().rsplit('/').next();
    if service == Some("csw")
        || service == Some("ows")
            && is_service_request(query.as_deref(), &body, "CSW", tastegeo_csw::NAMESPACE)
    {
        return csw::answer(&state, query, &headers, &body, Some(&workspace));
    }
    let hint = match service {
        Some("wms") => Some(Service::Wms),
        Some("wfs") => Some(Service::Wfs),
        Some("wcs") => Some(Service::Wcs),
        _ => None,
    };
    dispatch_ows(
        state,
        client_ip,
        headers,
        query,
        body,
        hint,
        Some(workspace),
    )
    .await
}

pub(super) fn bind_context(context: &mut RequestContext, workspace: &str) {
    context.workspace = Some(workspace.to_owned());
    context.parameters = context.parameters.with_value("WORKSPACE", workspace);
    for key in [
        "LAYERS",
        "QUERY_LAYERS",
        "LAYER",
        "TYPENAME",
        "TYPENAMES",
        "TYPENAME",
        "COVERAGE",
        "IDENTIFIER",
        "IDENTIFIERS",
        "COVERAGEID",
    ] {
        if let Some(value) = context.parameters.first(key) {
            // Preserve complex grouping for the native parser; only simple local identifiers
            // are qualified here. Canonical authorization below rejects cross-workspace names.
            if !value.contains(['(', ')', ' ']) {
                let value = value
                    .split(',')
                    .map(|n| {
                        if n.is_empty()
                            || n.contains(':')
                            || (key == "COVERAGEID" && n.contains("__"))
                        {
                            n.to_owned()
                        } else if key == "COVERAGEID" {
                            format!("{workspace}__{n}")
                        } else {
                            format!("{workspace}:{n}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                context.parameters = context.parameters.with_value(key, &value);
            }
        }
    }
}

pub(super) fn online_resource(base: &str, context: &RequestContext) -> String {
    let Some(workspace) = &context.workspace else {
        return base.to_owned();
    };
    let Ok(mut url) = reqwest::Url::parse(base) else {
        return base.to_owned();
    };
    let service = context.service.to_string().to_lowercase();
    {
        let Ok(mut path) = url.path_segments_mut() else {
            return base.to_owned();
        };
        path.pop_if_empty().pop().push(workspace).push(&service);
    }
    url.into()
}

pub(super) fn resource_in_scope(state: &AppState, context: &RequestContext, name: &str) -> bool {
    let Some(workspace) = &context.workspace else {
        return true;
    };
    let name = name.replace("__", ":");
    let Some((prefix, _)) = name.split_once(':') else {
        return false;
    };
    state
        .rest_catalog
        .as_ref()
        .and_then(|r| r.catalog_snapshot())
        .is_some_and(|(_, c)| {
            c.namespaces
                .get(prefix)
                .is_some_and(|n| &n.workspace == workspace)
        })
}

// A virtual service cannot reveal whether a foreign name exists in the global catalog.
pub(super) fn out_of_scope_response(
    state: &AppState,
    context: &RequestContext,
    canonical: Option<&[String]>,
) -> Option<Response> {
    if context.service == Service::Wcs
        && context.version.is_none()
        && context.parameters.first("COVERAGE").is_none()
    {
        return None;
    }
    context.workspace.as_ref()?;
    let (workspace, layer) = layer_rule_names(context, canonical)
        .into_iter()
        .find(|(w, l)| {
            !resource_in_scope(
                state,
                context,
                &w.as_ref().map_or_else(|| l.clone(), |w| format!("{w}:{l}")),
            )
        })?;
    let name = workspace.map_or_else(|| layer.clone(), |w| format!("{w}:{layer}"));
    let error = match context.service {
        Service::Wfs if context.operation.eq_ignore_ascii_case("Transaction") => {
            wfs_transaction_exception(&tastegeo_wfs::WfsError::UnknownType)
        }
        Service::Wfs
            if context
                .operation
                .eq_ignore_ascii_case("DescribeFeatureType") =>
        {
            wfs_exception(&tastegeo_wfs::WfsError::InvalidParameter(
                "DescribeFeatureType",
            ))
        }
        Service::Wfs => wfs_exception(&tastegeo_wfs::WfsError::InvalidParameter("TYPENAMES")),
        Service::Wms => tastegeo_wms::WmsError::LayerNotDefined(name).to_ogc_exception(),
        Service::Wcs if context.version.is_some_and(|v| v.major == 2) => OgcException {
            code: "NoSuchCoverage",
            locator: Some("coverageId".into()),
            message: "Requested coverage is missing".into(),
        },
        _ => return Some(StatusCode::NOT_FOUND.into_response()),
    };
    Some(ows_exception_response(
        context,
        &error,
        state.limits.max_output_bytes,
    ))
}

// Runs after authorization but before ReloadableOwsHandler can intercept a feature-save
// transaction. Backend capabilities may further restrict a COMPLETE service.
pub(super) fn level_denial(
    context: &RequestContext,
    settings: Option<&RuntimeServiceSettings>,
) -> Option<OgcException> {
    if context.workspace.is_none() || context.service != Service::Wfs {
        return None;
    }
    let settings = settings?;
    let level = settings.service_level.as_deref().unwrap_or("BASIC");
    let blocked = (level == "BASIC" && context.operation.eq_ignore_ascii_case("Transaction"))
        || (level != "COMPLETE"
            && ["LockFeature", "GetFeatureWithLock", "ReleaseLock"]
                .iter()
                .any(|op| context.operation.eq_ignore_ascii_case(op)));
    blocked.then(|| OgcException {
        code: "OperationNotSupported",
        locator: Some(context.operation.clone()),
        message: "Operation is unavailable at this service level".to_owned(),
    })
}

// GeoServer global Transaction applies ServiceLevel at execution; LockFeature itself
// does not. Do not infer permission to mutate from the advertised operation profile.
pub(super) fn global_level_denial(
    context: &RequestContext,
    settings: Option<&RuntimeServiceSettings>,
) -> Option<OgcException> {
    if context.service != Service::Wfs || !context.operation.eq_ignore_ascii_case("Transaction") {
        return None;
    }
    let settings = settings?;
    if settings
        .service_level
        .as_deref()
        .is_some_and(|v| v != "BASIC")
    {
        return None;
    }
    let v2 = context.version.is_some_and(|v| v.major == 2);
    Some(OgcException {
        code: if v2 {
            "OperationProcessingFailed"
        } else {
            "NoApplicableCode"
        },
        locator: v2.then(|| "Transaction".to_owned()),
        message: "Transaction support is not enabled".to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn foreign_transaction_scope_uses_the_unknown_type_error() {
        let state = AppState::new(RequestLimits::default());
        let mut context = RequestContext::from_query(
            "scope".into(),
            b"SERVICE=WFS&REQUEST=Transaction&VERSION=2.0.0",
        )
        .unwrap();
        bind_context(&mut context, "ne");
        let names = vec!["sf:archsites".to_owned()];
        let actual = out_of_scope_response(&state, &context, Some(&names)).unwrap();
        let expected = ows_exception_response(
            &context,
            &wfs_transaction_exception(&tastegeo_wfs::WfsError::UnknownType),
            state.limits.max_output_bytes,
        );
        assert_eq!(actual.status(), StatusCode::BAD_REQUEST);
        assert_eq!(actual.status(), expected.status());
        let actual = axum::body::to_bytes(actual.into_body(), 4096)
            .await
            .unwrap();
        let expected = axum::body::to_bytes(expected.into_body(), 4096)
            .await
            .unwrap();
        assert_eq!(actual, expected);
    }

    #[test]
    fn route_scope_overrides_query_scope_and_qualifies_only_local_names() {
        let mut c = RequestContext::from_query(
            "scope".into(),
            b"SERVICE=WMS&REQUEST=GetMap&WORKSPACE=other&LAYERS=roads,other:roads",
        )
        .unwrap();
        bind_context(&mut c, "sf");
        assert_eq!(c.workspace.as_deref(), Some("sf"));
        assert_eq!(c.parameters.first("WORKSPACE"), Some("sf"));
        assert_eq!(c.parameters.first("LAYERS"), Some("sf:roads,other:roads"));
        assert_eq!(
            workspace_from_uri("/rest/services/wms/workspaces/a%2Bb/settings").as_deref(),
            Some("a+b")
        );
    }

    #[test]
    fn workspace_level_blocks_transactions_before_feature_save_interception() {
        let mut c = RequestContext::from_query(
            "scope".into(),
            b"SERVICE=WFS&REQUEST=Transaction&VERSION=2.0.0",
        )
        .unwrap();
        assert!(level_denial(&c, None).is_none());
        c.workspace = Some("sf".into());
        assert!(level_denial(&c, None).is_none());
        let s = RuntimeServiceSettings {
            enabled: true,
            disabled_versions: vec![],
            title: "Features".into(),
            abstract_text: String::new(),
            service_level: Some("COMPLETE".into()),
            max_features: Some(10),
            feature_bounding: false,
        };
        assert!(level_denial(&c, Some(&s)).is_none());
        let mut basic = s.clone();
        basic.service_level = None;
        assert!(level_denial(&c, Some(&basic)).is_some());
    }

    #[tokio::test]
    async fn new_local_settings_do_not_clone_disabled_global_settings() {
        struct Disabled;
        #[async_trait]
        impl OwsHandler for Disabled {
            async fn handle(
                &self,
                _: &RequestContext,
                _: &[u8],
                _: Option<&Principal>,
            ) -> Result<OwsServiceResponse, OgcException> {
                unreachable!("this test exercises configuration, not request execution")
            }
            fn service_settings(&self, _: Service) -> Option<RuntimeServiceSettings> {
                Some(RuntimeServiceSettings {
                    enabled: false,
                    disabled_versions: vec!["2.0.0".into()],
                    title: "GLOBAL".into(),
                    abstract_text: "GLOBAL".into(),
                    service_level: Some("BASIC".into()),
                    max_features: Some(5),
                    feature_bounding: false,
                })
            }
        }
        let mut catalog = tastegeo_catalog::Catalog::default();
        catalog.workspaces.insert(
            "sf".into(),
            tastegeo_catalog::Workspace { name: "sf".into() },
        );
        let runtime = ReloadableOwsHandler::new_with_catalog(Arc::new(Disabled), catalog);
        let path = "/rest/services/wfs/workspaces/sf/settings.json";
        assert!(settings_for_uri(&runtime, Service::Wfs, path, false).is_none());
        let local = settings_for_uri(&runtime, Service::Wfs, path, true).unwrap();
        assert!(!local.enabled);
        assert_eq!(local.disabled_versions, Vec::<String>::new());
        assert_eq!(local.abstract_text, "");
        assert_eq!(local.service_level, None);
        assert_eq!(local.max_features, Some(0));
        runtime
            .set_workspace_service("sf", Service::Wfs, Some(local.clone()))
            .unwrap();
        assert_eq!(
            settings_for_uri(&runtime, Service::Wfs, path, true),
            Some(local)
        );
        assert!(!runtime.service_settings(Service::Wfs).unwrap().enabled);
    }

    #[tokio::test]
    async fn missing_override_delegates_global_behavior_without_a_synthetic_overlay() {
        struct Echo;
        #[async_trait]
        impl OwsHandler for Echo {
            async fn handle(
                &self,
                _: &RequestContext,
                _: &[u8],
                _: Option<&Principal>,
            ) -> Result<OwsServiceResponse, OgcException> {
                Ok(OwsServiceResponse {
                    status: StatusCode::OK,
                    content_type: "text/plain",
                    body: b"global".to_vec(),
                    stream: None,
                    cancellation: None,
                })
            }
            async fn handle_with_settings(
                &self,
                c: &RequestContext,
                b: &[u8],
                p: Option<&Principal>,
                s: Option<&RuntimeServiceSettings>,
            ) -> Result<OwsServiceResponse, OgcException> {
                let mut response = self.handle(c, b, p).await?;
                if s.is_some() {
                    response.body = b"local".to_vec();
                }
                Ok(response)
            }
            fn service_settings(&self, _: Service) -> Option<RuntimeServiceSettings> {
                Some(RuntimeServiceSettings {
                    enabled: true,
                    disabled_versions: vec![],
                    title: "GLOBAL".into(),
                    abstract_text: String::new(),
                    service_level: None,
                    max_features: None,
                    feature_bounding: false,
                })
            }
        }
        let mut catalog = tastegeo_catalog::Catalog::default();
        catalog.workspaces.insert(
            "sf".into(),
            tastegeo_catalog::Workspace { name: "sf".into() },
        );
        let runtime = ReloadableOwsHandler::new_with_catalog(Arc::new(Echo), catalog);
        let mut c =
            RequestContext::from_query("scope".into(), b"SERVICE=WMS&REQUEST=GetCapabilities")
                .unwrap();
        bind_context(&mut c, "sf");
        assert_eq!(runtime.handle(&c, &[], None).await.unwrap().body, b"global");
        let local = runtime.service_settings(Service::Wms).unwrap();
        runtime
            .set_workspace_service("sf", Service::Wms, Some(local))
            .unwrap();
        assert_eq!(runtime.handle(&c, &[], None).await.unwrap().body, b"local");
    }

    #[test]
    fn advertised_endpoints_preserve_the_virtual_scope_and_public_prefix() {
        let mut c =
            RequestContext::from_query("scope".into(), b"SERVICE=WMS&REQUEST=GetCapabilities")
                .unwrap();
        let base = "https://example.invalid/geoserver/ows";
        assert_eq!(online_resource(base, &c), base);
        bind_context(&mut c, "sf");
        assert_eq!(
            online_resource(base, &c),
            "https://example.invalid/geoserver/sf/wms"
        );
        c.service = Service::Wfs;
        assert_eq!(
            online_resource(base, &c),
            "https://example.invalid/geoserver/sf/wfs"
        );
        c.service = Service::Wcs;
        c.workspace = Some("a/b".into());
        assert_eq!(
            online_resource(base, &c),
            "https://example.invalid/geoserver/a%2Fb/wcs"
        );
    }
}
