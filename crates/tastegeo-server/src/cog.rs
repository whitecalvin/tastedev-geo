//! COG HTTP settings and secret-reference admission. Provider SDKs fail explicitly.
use crate::{AppState, StoreMutationError, exact_https_host};
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use tastegeo_store_geotiff::{CogAuthorization, CogHttpPolicy};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, tag = "type", rename_all = "kebab-case")]
enum Authentication {
    Basic {
        origin: String,
        username: String,
        password: String,
    },
    Bearer {
        origin: String,
        token: String,
    },
    SignedUrl {
        url: String,
    },
}

pub(super) fn policy(
    credential: Option<&tastegeo_catalog::SecretReference>,
) -> Result<CogHttpPolicy, StoreMutationError> {
    let mut policy = CogHttpPolicy::default();
    if let Some(reference) = credential {
        let resolver =
            tastegeo_security::SecretResolver::new(tastegeo_security::ProcessEnvironment);
        let secret = resolver
            .resolve(reference)
            .map_err(|_| StoreMutationError::Invalid)?;
        if secret.expose().len() > 16384 {
            return Err(StoreMutationError::Invalid);
        }
        let auth: Authentication =
            serde_json::from_str(secret.expose()).map_err(|_| StoreMutationError::Invalid)?;
        policy.authorization = Some(match auth {
            Authentication::Basic {
                origin,
                username,
                password,
            } => CogAuthorization::Basic {
                origin,
                username,
                password,
            },
            Authentication::Bearer { origin, token } => CogAuthorization::Bearer { origin, token },
            Authentication::SignedUrl { url } => CogAuthorization::SignedUrl(url),
        });
    }
    Ok(policy)
}

pub(super) fn endpoint(
    url: &str,
    reference: Option<&str>,
) -> Result<tastegeo_catalog::StoreEndpoint, StoreMutationError> {
    let url = url.strip_prefix("cog://").unwrap_or(url);
    if exact_https_host(url).is_none() {
        return Err(StoreMutationError::Invalid);
    }
    let credential = reference
        .map(tastegeo_catalog::SecretReference::environment)
        .transpose()
        .map_err(|_| StoreMutationError::Invalid)?;
    // Validate configuration and remote metadata before publishing any catalog entry.
    let policy = policy(credential.as_ref())?;
    let host = exact_https_host(url).ok_or(StoreMutationError::Invalid)?;
    tastegeo_store_geotiff::GeoTiffStore::open_cog(
        url,
        [host],
        "cog-admission",
        crate::MAX_RASTER_DECODE_BYTES,
        policy,
    )
    .map_err(|_| StoreMutationError::Invalid)?;
    Ok(tastegeo_catalog::StoreEndpoint::Remote {
        endpoint: url.to_owned(),
        credential,
    })
}

pub(super) fn settings_supported(settings: Option<&tastegeo_rest_api::CogSettingsInput>) -> bool {
    settings.is_none_or(|s| {
        s.range_reader_settings
            .as_deref()
            .is_none_or(|r| r == "HTTP")
            && s.use_caching_stream != Some(true)
    })
}

pub(super) fn raster_endpoint(
    state: &AppState,
    document: &tastegeo_rest_api::CoverageStoreInput,
    update: bool,
) -> Result<Option<tastegeo_catalog::StoreEndpoint>, Box<Response>> {
    if document
        .store_type
        .as_deref()
        .is_some_and(|v| v.eq_ignore_ascii_case("cog"))
    {
        if !settings_supported(document.cog_settings.as_ref()) {
            return Err(
                (StatusCode::BAD_REQUEST, "COG_PROVIDER_OR_CACHE_UNSUPPORTED")
                    .into_response()
                    .into(),
            );
        }
        let url = document.url.as_deref().ok_or_else(|| {
            (StatusCode::BAD_REQUEST, "COG_URL_AND_REFERENCE_REQUIRED").into_response()
        })?;
        return endpoint(url, document.credential_reference.as_deref())
            .map(Some)
            .map_err(|_| {
                Box::new(
                    (
                        StatusCode::BAD_REQUEST,
                        "COG_SOURCE_OR_CREDENTIALS_UNAVAILABLE",
                    )
                        .into_response(),
                )
            });
    }
    if document.credential_reference.is_some() || document.cog_settings.is_some() {
        return Err(StatusCode::BAD_REQUEST.into_response().into());
    }
    let Some(url) = document.url.as_deref() else {
        return if update {
            Ok(None)
        } else {
            Err((StatusCode::BAD_REQUEST, "coverage URL required")
                .into_response()
                .into())
        };
    };
    let mosaic = document
        .store_type
        .as_deref()
        .is_some_and(|kind| kind.eq_ignore_ascii_case("imagemosaic"));
    let source = state
        .data_dir_root
        .as_deref()
        .and_then(|root| crate::canonical_raster_source(root, url, mosaic))
        .ok_or_else(|| (StatusCode::BAD_REQUEST, "unsafe coverage URL").into_response())?;
    // The coverage names the CRS of a file that carries none; until then one stands in.
    if crate::open_raster_source(
        &source,
        &document.name,
        crate::MAX_RASTER_DECODE_BYTES,
        Some(tastegeo_crs::CrsId::Epsg(4326)),
    )
    .is_err()
    {
        return Err((StatusCode::BAD_REQUEST, "invalid raster source")
            .into_response()
            .into());
    }
    Ok(Some(tastegeo_catalog::StoreEndpoint::File { root: source }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_and_explicit_rejections_match_the_declared_http_profile() {
        use tastegeo_rest_api::CogSettingsInput;
        assert!(settings_supported(None));
        for provider in ["HTTP", "S3", "GS", "Azure", "unknown"] {
            for cache in [false, true] {
                assert_eq!(
                    settings_supported(Some(&CogSettingsInput {
                        range_reader_settings: Some(provider.into()),
                        use_caching_stream: Some(cache)
                    })),
                    provider == "HTTP" && !cache
                );
            }
        }
        for raw in [
            r#"{"type":"basic","origin":"https://example.com","username":"user","password":"synthetic"}"#,
            r#"{"type":"bearer","origin":"https://example.com","token":"synthetic"}"#,
            r#"{"type":"signed-url","url":"https://example.com/a?signature=synthetic"}"#,
        ] {
            assert!(serde_json::from_str::<Authentication>(raw).is_ok());
        }
        for raw in [
            r#"{"type":"s3","accessKey":"synthetic"}"#,
            r#"{"type":"bearer","token":"x","unexpected":true}"#,
        ] {
            assert!(serde_json::from_str::<Authentication>(raw).is_err());
        }
        assert!(endpoint("cog://s3://bucket/key", None).is_err());
        assert!(endpoint("https://example.com/a?signature=literal", None).is_err());
    }
}
