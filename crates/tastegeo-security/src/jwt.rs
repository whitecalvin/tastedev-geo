//! JSON Web Tokens from an `OpenID Connect` provider (Keycloak, Azure AD, …): `Authorization:
//! Bearer` tokens signed with RS256 or ES256 are checked against the provider's public keys (JWKS),
//! the issuer, audience and lifetime, and become a principal whose roles come from a claim.

use std::collections::{BTreeMap, BTreeSet};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::Principal;

const MAX_TOKEN_BYTES: usize = 16 * 1024;
const MAX_JWKS_BYTES: usize = 256 * 1024;
const MAX_ROLE_MAP: usize = 256;

fn default_user_claim() -> String {
    "preferred_username".to_owned()
}

fn default_roles_claim() -> String {
    "roles".to_owned()
}

const fn default_leeway() -> u32 {
    60
}

/// How bearer JWTs are trusted. Stored with the security directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct JwtSettings {
    pub enabled: bool,
    /// The `iss` every token must carry (the provider's issuer URL).
    pub issuer: String,
    /// An `aud` the token must name; any audience when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<String>,
    /// Where the provider publishes its keys (`…/protocol/openid-connect/certs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jwks_uri: Option<String>,
    /// Keys given directly (a JWKS document), instead of `jwks_uri`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jwks: Option<String>,
    /// The claim holding the user name (`sub` when the claim is missing).
    #[serde(default = "default_user_claim")]
    pub user_claim: String,
    /// The claim holding the roles; dotted for nested claims (`realm_access.roles`).
    #[serde(default = "default_roles_claim")]
    pub roles_claim: String,
    /// Provider role → server role. Roles not listed keep their name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub role_map: BTreeMap<String, String>,
    /// Seconds of clock difference allowed for `exp` and `nbf`.
    #[serde(default = "default_leeway")]
    pub leeway_seconds: u32,
}

#[derive(Debug, Clone, Copy, Error, PartialEq, Eq)]
pub enum JwtError {
    #[error("the token is malformed")]
    Malformed,
    #[error("the token is signed with an unsupported algorithm")]
    Algorithm,
    #[error("no key matches the token")]
    UnknownKey,
    #[error("the signature does not match")]
    Signature,
    #[error("the token has expired")]
    Expired,
    #[error("the token is not valid yet")]
    NotYetValid,
    #[error("the token comes from another issuer")]
    Issuer,
    #[error("the token is for another audience")]
    Audience,
    #[error("the settings are invalid")]
    Settings,
}

fn valid_url(text: &str) -> bool {
    text.len() <= 512
        && (text.starts_with("https://") || text.starts_with("http://"))
        && !text
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
}

impl JwtSettings {
    /// Checks the URLs, claim names, role map and inline keys.
    ///
    /// # Errors
    /// Returns [`JwtError::Settings`] for a bad value.
    pub fn validate(&self) -> Result<(), JwtError> {
        let name = |text: &str| {
            !text.is_empty()
                && text.len() <= 128
                && text.chars().all(|character| {
                    character.is_ascii_alphanumeric()
                        || matches!(character, '_' | '-' | '.' | ':' | '/')
                })
        };
        if !valid_url(&self.issuer)
            || self
                .audience
                .as_deref()
                .is_some_and(|audience| audience.is_empty() || audience.len() > 256)
            || self.jwks_uri.as_deref().is_some_and(|uri| !valid_url(uri))
            || !name(&self.user_claim)
            || !name(&self.roles_claim)
            || self.role_map.len() > MAX_ROLE_MAP
            || self.role_map.iter().any(|(from, to)| {
                from.is_empty() || from.len() > 256 || to.is_empty() || to.len() > 256
            })
            || self.leeway_seconds > 3600
        {
            return Err(JwtError::Settings);
        }
        if let Some(jwks) = &self.jwks {
            JwtKeys::parse(jwks.as_bytes())?;
        } else if self.enabled && self.jwks_uri.is_none() {
            return Err(JwtError::Settings);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum KeyMaterial {
    Rsa {
        n: Vec<u8>,
        e: Vec<u8>,
    },
    /// An uncompressed P-256 point (`0x04 || x || y`).
    P256(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    kid: Option<String>,
    material: KeyMaterial,
}

/// The public keys of a provider (a JWKS document).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JwtKeys {
    keys: Vec<Key>,
}

fn base64url(text: &str) -> Result<Vec<u8>, JwtError> {
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(text.trim_end_matches('='))
        .map_err(|_| JwtError::Malformed)
}

impl JwtKeys {
    /// Reads the RSA and P-256 keys of a JWKS document; other keys are skipped.
    ///
    /// # Errors
    /// Returns [`JwtError::Settings`] for a document that is not a JWKS or holds no usable key.
    pub fn parse(document: &[u8]) -> Result<Self, JwtError> {
        if document.len() > MAX_JWKS_BYTES {
            return Err(JwtError::Settings);
        }
        let value: serde_json::Value =
            serde_json::from_slice(document).map_err(|_| JwtError::Settings)?;
        let keys = value["keys"]
            .as_array()
            .ok_or(JwtError::Settings)?
            .iter()
            .filter(|key| key["use"].as_str().is_none_or(|usage| usage == "sig"))
            .filter_map(|key| {
                let text = |name: &str| key[name].as_str().map(base64url);
                let material = match key["kty"].as_str()? {
                    "RSA" => KeyMaterial::Rsa {
                        n: text("n")?.ok()?,
                        e: text("e")?.ok()?,
                    },
                    "EC" if key["crv"].as_str() == Some("P-256") => {
                        let (x, y) = (text("x")?.ok()?, text("y")?.ok()?);
                        if x.len() != 32 || y.len() != 32 {
                            return None;
                        }
                        let mut point = vec![4];
                        point.extend_from_slice(&x);
                        point.extend_from_slice(&y);
                        KeyMaterial::P256(point)
                    }
                    _ => return None,
                };
                Some(Key {
                    kid: key["kid"].as_str().map(str::to_owned),
                    material,
                })
            })
            .collect::<Vec<_>>();
        if keys.is_empty() {
            return Err(JwtError::Settings);
        }
        Ok(Self { keys })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Whether a key with this id is known.
    #[must_use]
    pub fn has_kid(&self, kid: &str) -> bool {
        self.keys.iter().any(|key| key.kid.as_deref() == Some(kid))
    }
}

/// Whether a bearer credential has the three parts of a JWT.
#[must_use]
pub fn looks_like_jwt(token: &str) -> bool {
    token.len() <= MAX_TOKEN_BYTES && token.split('.').count() == 3 && token.starts_with("ey")
}

/// The key id (`kid`) in a token's header, if it names one.
#[must_use]
pub fn token_kid(token: &str) -> Option<String> {
    let header = base64url(token.split('.').next()?).ok()?;
    let header: serde_json::Value = serde_json::from_slice(&header).ok()?;
    header["kid"].as_str().map(str::to_owned)
}

/// A claim by dotted path (`realm_access.roles`).
fn claim<'a>(claims: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    path.split('.')
        .try_fold(claims, |value, part| value.get(part))
}

/// Whether the signature of `message` matches one of the keys the header allows.
fn signature_matches(
    algorithm: &str,
    kid: Option<&str>,
    keys: &JwtKeys,
    message: &[u8],
    signature: &[u8],
) -> Result<(), JwtError> {
    let candidates = keys
        .keys
        .iter()
        .filter(|key| kid.is_none_or(|kid| key.kid.as_deref() == Some(kid)));
    let checks = match algorithm {
        "RS256" => candidates
            .filter_map(|key| match &key.material {
                KeyMaterial::Rsa { n, e } => Some(
                    ring::signature::RsaPublicKeyComponents { n, e }
                        .verify(
                            &ring::signature::RSA_PKCS1_2048_8192_SHA256,
                            message,
                            signature,
                        )
                        .is_ok(),
                ),
                KeyMaterial::P256(_) => None,
            })
            .collect::<Vec<_>>(),
        "ES256" => candidates
            .filter_map(|key| match &key.material {
                KeyMaterial::P256(point) => Some(
                    ring::signature::UnparsedPublicKey::new(
                        &ring::signature::ECDSA_P256_SHA256_FIXED,
                        point,
                    )
                    .verify(message, signature)
                    .is_ok(),
                ),
                KeyMaterial::Rsa { .. } => None,
            })
            .collect::<Vec<_>>(),
        _ => return Err(JwtError::Algorithm),
    };
    if checks.is_empty() {
        return Err(JwtError::UnknownKey);
    }
    if checks.iter().any(|ok| *ok) {
        Ok(())
    } else {
        Err(JwtError::Signature)
    }
}

/// Checks a bearer JWT and returns its user and roles (the provider's roles mapped, plus
/// `reader`). `now` is seconds since 1970.
///
/// # Errors
/// Returns why the token is not accepted.
pub fn verify(
    token: &str,
    settings: &JwtSettings,
    keys: &JwtKeys,
    now: u64,
) -> Result<Principal, JwtError> {
    if !looks_like_jwt(token) {
        return Err(JwtError::Malformed);
    }
    let mut parts = token.split('.');
    let (Some(header_part), Some(claims_part), Some(signature_part)) =
        (parts.next(), parts.next(), parts.next())
    else {
        return Err(JwtError::Malformed);
    };
    let header: serde_json::Value =
        serde_json::from_slice(&base64url(header_part)?).map_err(|_| JwtError::Malformed)?;
    let algorithm = header["alg"].as_str().ok_or(JwtError::Malformed)?;
    let message = &token.as_bytes()[..header_part.len() + 1 + claims_part.len()];
    signature_matches(
        algorithm,
        header["kid"].as_str(),
        keys,
        message,
        &base64url(signature_part)?,
    )?;
    let claims: serde_json::Value =
        serde_json::from_slice(&base64url(claims_part)?).map_err(|_| JwtError::Malformed)?;
    let leeway = u64::from(settings.leeway_seconds);
    let expires = claims["exp"].as_u64().ok_or(JwtError::Malformed)?;
    if now > expires.saturating_add(leeway) {
        return Err(JwtError::Expired);
    }
    if claims["nbf"]
        .as_u64()
        .is_some_and(|not_before| now.saturating_add(leeway) < not_before)
    {
        return Err(JwtError::NotYetValid);
    }
    let issuer = claims["iss"].as_str().unwrap_or_default();
    if issuer.trim_end_matches('/') != settings.issuer.trim_end_matches('/') {
        return Err(JwtError::Issuer);
    }
    if let Some(audience) = &settings.audience {
        let matches = match &claims["aud"] {
            serde_json::Value::String(value) => value == audience,
            serde_json::Value::Array(values) => {
                values.iter().any(|value| value.as_str() == Some(audience))
            }
            _ => false,
        };
        if !matches {
            return Err(JwtError::Audience);
        }
    }
    let subject = claim(&claims, &settings.user_claim)
        .and_then(serde_json::Value::as_str)
        .or_else(|| claims["sub"].as_str())
        .filter(|subject| !subject.is_empty() && subject.len() <= 256)
        .ok_or(JwtError::Malformed)?;
    let provider_roles: Vec<String> = match claim(&claims, &settings.roles_claim) {
        Some(serde_json::Value::Array(values)) => values
            .iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect(),
        Some(serde_json::Value::String(value)) => {
            value.split_whitespace().map(str::to_owned).collect()
        }
        _ => Vec::new(),
    };
    let mut roles = provider_roles
        .into_iter()
        .take(256)
        .map(|role| settings.role_map.get(&role).cloned().unwrap_or(role))
        .filter(|role| !role.is_empty() && role.len() <= 256)
        .collect::<BTreeSet<_>>();
    roles.insert("reader".to_owned());
    Ok(Principal::authenticated(subject, roles))
}

#[cfg(test)]
mod tests {
    use super::*;

    // A test-only RSA key (made for these tests, used nowhere else) and a token it signed for
    // `kim`, valid until 2100.
    const RSA_N: &str = "qjUEwqqWOie1d-S8dby6CrGM0F6Fu3MRYGkuTSCuXHYIep060h9nw8t4tuyeEe1OY11bkLGGRN9OGVNN1IhlSSgpEZ5OxkTWfguyD-0YA6djjMI4oRMjW5gPTV2ItAZQNpiTqEfC_Az1Tday3JsiqWHQE0s0a_WKfpfDdjCu2uYIpLoOIdMUpDklgJToljTQRYX_QaymNqkGkPXHwU58M8dv18THxUklPP_r-jNwAORo6QuANrl3wi7XucAhfV5dCQ4iv9MMOOECMGDl1Z-0d6T1B-SKIX7u1ZjEJgynmKHpKWXCI9X6ARNOzIooCtUMvI4_dEeBuXeUL1Z9ttyK_Q";
    const RSA_TOKEN: &str = "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6InJzYS0xIn0.eyJpc3MiOiJodHRwczovL2lkcC5leGFtcGxlLmludmFsaWQvcmVhbG1zL2RlbW8iLCJhdWQiOlsiYWNjb3VudCIsInRhc3RlZ2VvIl0sInByZWZlcnJlZF91c2VybmFtZSI6ImtpbSIsInJlYWxtX2FjY2VzcyI6eyJyb2xlcyI6WyJnaXMtZWRpdG9yIiwib2ZmbGluZV9hY2Nlc3MiXX0sImV4cCI6NDEwMjQ0NDgwMCwiaWF0IjoxNzYwMDAwMDAwfQ.MArWkWwGTQYGH60rwefZbNF6jaGQ-HTfMp5mAWY2v6pBmV2uzV0XLOWr2HUYnurUS-PoBIBQ2BxbGuv-2ZhZBmDhzBcs_KbE4g-tvqBaT8Jd8zCOxXRC8zM5DOQB3XsJFZay5fWgxt5EACLxdts-tI5fC86sxpljqqPAXg1t7MeOMXi2AcyasGQdv_SL2dTy6BgYfu_5Okh8FFNGRI0eSGzwDDWYu3LRKXnaqdADsMjRa2ANypOGra3niRVlWugQ_FRFBE_kE--Kv9sMWJKJGQwDmtAoCEjvDe4NrGfsre7Ur0rt2Reco4erjtRaG1HAT8wBTwku3l6VD_KC7QND_g";

    fn settings(jwks: String) -> JwtSettings {
        JwtSettings {
            enabled: true,
            issuer: "https://idp.example.invalid/realms/demo".into(),
            audience: Some("tastegeo".into()),
            jwks_uri: None,
            jwks: Some(jwks),
            user_claim: default_user_claim(),
            roles_claim: "realm_access.roles".into(),
            role_map: BTreeMap::from([("gis-editor".into(), "editor".into())]),
            leeway_seconds: 60,
        }
    }

    fn rsa_jwks() -> String {
        format!(
            r#"{{"keys":[{{"kty":"RSA","kid":"rsa-1","use":"sig","alg":"RS256","n":"{RSA_N}","e":"AQAB"}}]}}"#
        )
    }

    #[test]
    fn verifies_rs256_tokens_and_maps_roles() {
        let settings = settings(rsa_jwks());
        settings.validate().unwrap();
        let keys = JwtKeys::parse(rsa_jwks().as_bytes()).unwrap();
        let principal = verify(RSA_TOKEN, &settings, &keys, 1_800_000_000).unwrap();
        assert_eq!(principal.subject, "kim");
        assert!(principal.roles.contains("editor"), "{:?}", principal.roles);
        assert!(principal.roles.contains("offline_access"));
        assert!(principal.roles.contains("reader"));
        assert!(!principal.roles.contains("anonymous-reader"));
        assert_eq!(token_kid(RSA_TOKEN).as_deref(), Some("rsa-1"));

        assert_eq!(
            verify(RSA_TOKEN, &settings, &keys, 4_102_444_800 + 61),
            Err(JwtError::Expired)
        );
        let other = JwtSettings {
            issuer: "https://other.invalid".into(),
            ..settings.clone()
        };
        assert_eq!(
            verify(RSA_TOKEN, &other, &keys, 1_800_000_000),
            Err(JwtError::Issuer)
        );
        let audience = JwtSettings {
            audience: Some("someone".into()),
            ..settings.clone()
        };
        assert_eq!(
            verify(RSA_TOKEN, &audience, &keys, 1_800_000_000),
            Err(JwtError::Audience)
        );
        // A changed claim breaks the signature.
        let mut parts = RSA_TOKEN.split('.').collect::<Vec<_>>();
        let forged = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(
            String::from_utf8(base64url(parts[1]).unwrap())
                .unwrap()
                .replace("kim", "lee"),
        );
        parts[1] = &forged;
        assert_eq!(
            verify(&parts.join("."), &settings, &keys, 1_800_000_000),
            Err(JwtError::Signature)
        );
    }

    #[test]
    fn verifies_es256_tokens() {
        use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair as _};
        let random = ring::rand::SystemRandom::new();
        let pkcs8 =
            EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &random).unwrap();
        let pair =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &random)
                .unwrap();
        let point = pair.public_key().as_ref();
        let encode = |bytes: &[u8]| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
        let jwks = format!(
            r#"{{"keys":[{{"kty":"EC","crv":"P-256","kid":"ec-1","x":"{}","y":"{}"}},{{"kty":"oct","k":"c2VjcmV0"}}]}}"#,
            encode(&point[1..33]),
            encode(&point[33..65])
        );
        let header = encode(br#"{"alg":"ES256","kid":"ec-1"}"#);
        let claims = encode(
            br#"{"iss":"https://idp.example.invalid/realms/demo/","aud":"tastegeo","sub":"u-1","roles":"admin viewer","exp":2000000000,"nbf":1700000000}"#,
        );
        let message = format!("{header}.{claims}");
        let signature = pair.sign(&random, message.as_bytes()).unwrap();
        let token = format!("{message}.{}", encode(signature.as_ref()));
        let settings = JwtSettings {
            roles_claim: "roles".into(),
            role_map: BTreeMap::new(),
            ..settings(jwks.clone())
        };
        let keys = JwtKeys::parse(jwks.as_bytes()).unwrap();
        assert_eq!(keys.len(), 1, "the symmetric key is skipped");
        let principal = verify(&token, &settings, &keys, 1_800_000_000).unwrap();
        assert_eq!(
            principal.subject, "u-1",
            "sub when the user claim is missing"
        );
        assert!(principal.roles.contains("admin") && principal.roles.contains("viewer"));
        assert_eq!(
            verify(&token, &settings, &keys, 1_600_000_000),
            Err(JwtError::NotYetValid)
        );
        let none = format!("{}.{claims}.", encode(br#"{"alg":"none"}"#));
        assert!(verify(&none, &settings, &keys, 1_800_000_000).is_err());
        let hs = format!(
            "{}.{claims}.{}",
            encode(br#"{"alg":"HS256"}"#),
            encode(b"x")
        );
        assert_eq!(
            verify(&hs, &settings, &keys, 1_800_000_000),
            Err(JwtError::Algorithm)
        );
    }

    #[test]
    fn validates_settings() {
        assert!(settings(rsa_jwks()).validate().is_ok());
        assert!(
            JwtSettings {
                issuer: "ftp://x".into(),
                ..settings(rsa_jwks())
            }
            .validate()
            .is_err()
        );
        assert!(
            JwtSettings {
                jwks: Some("{}".into()),
                ..settings(rsa_jwks())
            }
            .validate()
            .is_err()
        );
        assert!(
            JwtSettings {
                jwks: None,
                jwks_uri: None,
                ..settings(rsa_jwks())
            }
            .validate()
            .is_err()
        );
        assert!(
            JwtSettings {
                jwks: None,
                jwks_uri: Some("https://idp.example.invalid/certs".into()),
                ..settings(rsa_jwks())
            }
            .validate()
            .is_ok()
        );
        assert!(looks_like_jwt(RSA_TOKEN) && !looks_like_jwt("static-token"));
    }
}
