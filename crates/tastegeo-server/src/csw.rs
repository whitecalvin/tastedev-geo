//! CSW 2.0.2 (`/csw`, see tastegeo-csw): the layers and layer groups of the active catalog as
//! Dublin Core records.
//!
//! The catalogue has no grant of its own. A record is there for a caller who may read its layer
//! through one of the map services, by the same service grants and layer rules that cut the
//! capabilities of those services.

use std::collections::BTreeMap;

use axum::extract::{RawQuery, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tastegeo_catalog::{Catalog, CatalogBounds, ResourceKind};
use tastegeo_csw::{CswException, Record};
use tastegeo_ogc_common::Service;
use tastegeo_security::{Action, CatalogMode, Decision, LayerRuleMode, Principal};

use super::{AppState, SecuredResource};

const SERVICES: [(Service, &str, &str); 4] = [
    (Service::Wms, "OGC:WMS", "/wms"),
    (Service::Wfs, "OGC:WFS", "/wfs"),
    (Service::Wcs, "OGC:WCS", "/wcs"),
    (Service::Wmts, "OGC:WMTS", "/gwc/service/wmts"),
];

pub(super) async fn endpoint(
    State(state): State<AppState>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let form = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/x-www-form-urlencoded"));
    let parsed = if body.is_empty() {
        tastegeo_csw::parse_kvp(query.unwrap_or_default().as_bytes())
    } else if form {
        tastegeo_csw::parse_kvp(&body)
    } else {
        tastegeo_csw::parse_xml(&body, state.limits.max_body_bytes)
    };
    let request = match parsed {
        Ok(request) => request,
        Err(exception) => return refused(&exception),
    };
    let Ok(Some(principal)) = state.authenticator.authenticate(&headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some((_, catalog)) = state
        .rest_catalog
        .as_ref()
        .and_then(|runtime| runtime.catalog_snapshot())
    else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let root = super::ogc_features::public_root(&state, &headers);
    let records = records(&state, &principal, &catalog, &root);
    if records.is_empty()
        && !SERVICES
            .iter()
            .any(|(service, ..)| granted(&state, &principal, *service, None))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    match tastegeo_csw::respond(&request, &records, &format!("{root}/csw")) {
        Ok(xml) if xml.len() > state.limits.max_output_bytes => refused(&CswException {
            code: "NoApplicableCode",
            locator: None,
            message: "the answer is larger than this server returns; lower maxRecords".to_owned(),
        }),
        Ok(xml) => xml_response(StatusCode::OK, xml),
        Err(exception) => refused(&exception),
    }
}

fn refused(exception: &CswException) -> Response {
    xml_response(StatusCode::BAD_REQUEST, exception.to_xml())
}

fn xml_response(status: StatusCode, xml: String) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "application/xml; charset=UTF-8")],
        xml,
    )
        .into_response()
}

fn granted(state: &AppState, principal: &Principal, service: Service, layer: Option<&str>) -> bool {
    let resource = SecuredResource {
        service: service.to_string(),
        workspace: None,
        layer: layer.map(ToOwned::to_owned),
    };
    state
        .policy
        .authorize(Some(principal), Action::Read, &resource)
        == Decision::Allow
}

/// The records `principal` may see, by name.
fn records(state: &AppState, principal: &Principal, catalog: &Catalog, root: &str) -> Vec<Record> {
    let Some(runtime) = &state.rest_catalog else {
        return Vec::new();
    };
    let rules = runtime.layer_rules();
    let challenge = runtime.security_directory().catalog_mode == CatalogMode::Challenge;
    let enabled = SERVICES.map(|(service, ..)| {
        state
            .ows_handler
            .as_ref()
            .and_then(|handler| handler.scoped_service_settings(service, None))
            .is_none_or(|settings| settings.enabled)
    });
    // Addresses of the services that offer a layer to this caller; none hides the record.
    let references = |name: &str, offered: &[Service]| {
        let (workspace, layer) = name
            .split_once(':')
            .map_or((None, name), |(workspace, layer)| (Some(workspace), layer));
        if !challenge && !rules.permits(&principal.roles, workspace, layer, LayerRuleMode::Read) {
            return Vec::new();
        }
        SERVICES
            .iter()
            .zip(enabled)
            .filter(|((service, ..), enabled)| {
                *enabled
                    && offered.contains(service)
                    && granted(state, principal, *service, Some(name))
            })
            .map(|((service, scheme, path), _)| {
                (
                    (*scheme).to_owned(),
                    format!("{root}{path}?service={service}&request=GetCapabilities"),
                )
            })
            .collect()
    };
    let mut found = BTreeMap::new();
    for (name, layer) in &catalog.layers {
        let coverage = catalog
            .resources
            .get(&layer.resource)
            .is_some_and(|resource| resource.kind == ResourceKind::Coverage);
        let data = if coverage { Service::Wcs } else { Service::Wfs };
        let references = references(name, &[Service::Wms, data, Service::Wmts]);
        if references.is_empty() {
            continue;
        }
        let record = layer_record(catalog, name, &layer.resource, references);
        found.insert(name.clone(), record);
    }
    let mut groups = Vec::new();
    for (name, group) in &catalog.layer_groups {
        let references = references(name, &[Service::Wms, Service::Wmts]);
        if references.is_empty() {
            continue;
        }
        // The extent of the members this caller sees.
        let bounds = group
            .layers
            .iter()
            .filter_map(|member| found.get(member)?.bounds)
            .reduce(|one, two| {
                [
                    one[0].min(two[0]),
                    one[1].min(two[1]),
                    one[2].max(two[2]),
                    one[3].max(two[3]),
                ]
            });
        groups.push(Record {
            id: name.clone(),
            title: group
                .title
                .clone()
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| name.clone()),
            abstract_text: group
                .abstract_text
                .clone()
                .filter(|text| !text.trim().is_empty()),
            subjects: Vec::new(),
            references,
            bounds,
        });
    }
    for group in groups {
        found.entry(group.id.clone()).or_insert(group);
    }
    found.into_values().collect()
}

fn layer_record(
    catalog: &Catalog,
    name: &str,
    resource: &str,
    mut references: Vec<(String, String)>,
) -> Record {
    let metadata = catalog.resource_metadata.get(resource);
    references.extend(metadata.into_iter().flat_map(|metadata| {
        metadata
            .metadata_links
            .iter()
            .map(|link| (link.mime_type.clone(), link.location.clone()))
    }));
    Record {
        id: name.to_owned(),
        title: metadata
            .map(|metadata| metadata.title.clone())
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| name.to_owned()),
        abstract_text: metadata
            .and_then(|metadata| metadata.abstract_text.clone())
            .filter(|text| !text.trim().is_empty()),
        subjects: metadata.map_or_else(Vec::new, |metadata| metadata.keywords.clone()),
        references,
        bounds: metadata
            .and_then(|metadata| metadata.geographic_bounds.as_ref())
            .and_then(degrees),
    }
}

fn degrees(bounds: &CatalogBounds) -> Option<[f64; 4]> {
    let values = [&bounds.min_x, &bounds.min_y, &bounds.max_x, &bounds.max_y]
        .map(|value| value.parse::<f64>().ok().filter(|value| value.is_finite()));
    match values {
        [Some(west), Some(south), Some(east), Some(north)] => Some([west, south, east, north]),
        _ => None,
    }
}
