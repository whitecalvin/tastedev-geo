//! `/rest/settings/contact`: who runs this server, as the service documents and the catalogue
//! records name them. The names of the values are those of `GeoServer`.

use std::fmt::Write as _;

use axum::extract::{OriginalUri, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tastegeo_security::Action;

use super::{
    AboutRepresentation, AppState, DurableRestStateError, MutationUnavailable,
    ReloadableOwsHandler, RestRepresentation, apply_catalog_mutation, authorize_rest_collection,
    bounded_json, emit_rest_success, negotiated_about_representation, rest_denial,
    rest_mutation_response, url_check_request_representation,
};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ContactMutationError {
    Unavailable,
    Invalid,
}

impl MutationUnavailable for ContactMutationError {
    fn unavailable() -> Self {
        Self::Unavailable
    }
}

impl From<DurableRestStateError> for ContactMutationError {
    fn from(_: DurableRestStateError) -> Self {
        Self::Unavailable
    }
}

impl ReloadableOwsHandler {
    /// Changes the values given and keeps the others; an empty one is taken away.
    fn update_contact(&self, values: &[(String, String)]) -> Result<u64, ContactMutationError> {
        let mut active = self
            .active
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(current) = &active.catalog else {
            return Err(ContactMutationError::Unavailable);
        };
        let mut next = current.as_ref().clone();
        let mut contact = next.contact.take().unwrap_or_default();
        for (name, value) in values {
            contact
                .set(name, value)
                .map_err(|_| ContactMutationError::Invalid)?;
        }
        next.contact =
            (contact != tastegeo_catalog::ImportedContactMetadata::default()).then_some(contact);
        self.publish_catalog(&mut active, next)?;
        active.generation += 1;
        Ok(active.generation)
    }
}

pub(super) async fn read(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Response {
    let principal = rest_principal!(
        &state,
        &headers,
        Action::Read,
        authorize_rest_collection(&state, &headers, Action::Read, "settings")
    );
    let Some((_, catalog)) = state
        .rest_catalog
        .as_ref()
        .and_then(|runtime| runtime.catalog_snapshot())
    else {
        return (StatusCode::SERVICE_UNAVAILABLE, "catalog unavailable").into_response();
    };
    let values = catalog
        .contact
        .clone()
        .unwrap_or_default()
        .named()
        .into_iter()
        .filter(|(_, value)| !value.is_empty());
    let response = if matches!(
        negotiated_about_representation(uri.path(), &headers),
        AboutRepresentation::Xml
    ) {
        let mut xml = String::from("<contact>");
        for (name, value) in values {
            let _ = write!(
                xml,
                "<{name}>{}</{name}>",
                quick_xml::escape::escape(&value)
            );
        }
        xml.push_str("</contact>");
        ([(header::CONTENT_TYPE, "application/xml")], xml).into_response()
    } else {
        let values = values
            .map(|(name, value)| (name.to_owned(), value.into()))
            .collect::<serde_json::Map<_, _>>();
        bounded_json(&serde_json::json!({ "contact": values }), 256 * 1024)
    };
    emit_rest_success(&state, &headers, &principal, Action::Read, "contact-read");
    response
}

pub(super) async fn write(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let principal = rest_principal!(
        &state,
        &headers,
        Action::Write,
        authorize_rest_collection(&state, &headers, Action::Write, "settings")
    );
    let Some(representation) = url_check_request_representation(&headers) else {
        return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
    };
    let limit = state.limits.max_body_bytes;
    let parsed = match representation {
        RestRepresentation::Json => tastegeo_rest_api::parse_contact_json(&body, limit),
        RestRepresentation::Xml => tastegeo_rest_api::parse_contact_xml(&body, limit),
    };
    let invalid = || (StatusCode::BAD_REQUEST, "invalid contact document").into_response();
    let Ok(values) = parsed else {
        return invalid();
    };
    let Some(runtime) = &state.rest_catalog else {
        return (StatusCode::SERVICE_UNAVAILABLE, "catalog unavailable").into_response();
    };
    match apply_catalog_mutation(&state, runtime, |staged| staged.update_contact(&values)).await {
        Ok(generation) => {
            emit_rest_success(
                &state,
                &headers,
                &principal,
                Action::Write,
                "contact-updated",
            );
            rest_mutation_response(StatusCode::OK, generation)
        }
        Err(ContactMutationError::Invalid) => invalid(),
        Err(ContactMutationError::Unavailable) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
