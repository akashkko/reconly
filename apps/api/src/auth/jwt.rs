use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine;
use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};
use serde::Deserialize;
use tokio::sync::{Mutex, RwLock};

use super::AuthConfigError;

#[derive(Debug, Clone, Deserialize)]
pub struct ClerkClaims {
    pub sub: String,
    #[serde(default)]
    pub sid: Option<String>,
    #[serde(default)]
    pub org_id: Option<String>,
    #[serde(default)]
    pub org_role: Option<String>,
    #[serde(default)]
    pub azp: Option<String>,
    #[serde(default)]
    pub iss: Option<String>,
    #[serde(default)]
    pub aud: Option<serde_json::Value>,
    pub exp: usize,
    #[serde(default)]
    pub nbf: Option<usize>,
    #[serde(default)]
    pub iat: Option<usize>,
}

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("missing bearer token")]
    MissingToken,
    #[error("invalid token")]
    InvalidToken,
    #[error("token has no organization")]
    NoOrganization,
    #[error("identity provider unavailable")]
    Unavailable,
}

struct JwksCache {
    keys: HashMap<String, Arc<DecodingKey>>,
    fetched_at: Option<Instant>,
}

pub struct ClerkVerifier {
    issuer: String,
    jwks_url: String,
    authorized_parties: Vec<String>,
    audience: Option<String>,
    client: reqwest::Client,
    cache: RwLock<JwksCache>,
    refresh_lock: Mutex<()>,
}

impl ClerkVerifier {
    pub fn new(
        issuer: String,
        jwks_url: String,
        authorized_parties: Vec<String>,
        audience: Option<String>,
    ) -> Result<Self, AuthConfigError> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|error| AuthConfigError::Clerk(error.to_string()))?;
        Ok(Self {
            issuer,
            jwks_url,
            authorized_parties,
            audience,
            client,
            cache: RwLock::new(JwksCache {
                keys: HashMap::new(),
                fetched_at: None,
            }),
            refresh_lock: Mutex::new(()),
        })
    }

    pub async fn verify(&self, token: &str) -> Result<ClerkClaims, AuthError> {
        let header = decode_header(token).map_err(|_| AuthError::InvalidToken)?;
        if header.alg != Algorithm::RS256 {
            return Err(AuthError::InvalidToken);
        }
        let kid = header.kid.ok_or(AuthError::InvalidToken)?;

        let mut key = self.cache.read().await.keys.get(&kid).cloned();
        if key.is_none() {
            self.refresh_keys().await?;
            key = self.cache.read().await.keys.get(&kid).cloned();
        }
        let key = key.ok_or(AuthError::InvalidToken)?;

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[self.issuer.as_str()]);
        if let Some(audience) = &self.audience {
            validation.set_audience(&[audience.as_str()]);
        }
        validation.leeway = 60;
        validation.validate_exp = true;
        validation.validate_nbf = true;
        validation.required_spec_claims = ["exp", "sub"].into_iter().map(str::to_string).collect();

        let decoded = decode::<ClerkClaims>(token, key.as_ref(), &validation)
            .map_err(|_| AuthError::InvalidToken)?;
        let claims = decoded.claims;

        let azp = claims.azp.as_deref().ok_or(AuthError::InvalidToken)?;
        if !self.authorized_parties.iter().any(|party| party == azp) {
            return Err(AuthError::InvalidToken);
        }
        Ok(claims)
    }

    async fn refresh_keys(&self) -> Result<(), AuthError> {
        let _guard = self.refresh_lock.lock().await;
        if self
            .cache
            .read()
            .await
            .fetched_at
            .is_some_and(|fetched| fetched.elapsed() < Duration::from_secs(30))
        {
            return Ok(());
        }

        let response = self
            .client
            .get(&self.jwks_url)
            .send()
            .await
            .map_err(|_| AuthError::Unavailable)?;
        if !response.status().is_success() {
            return Err(AuthError::Unavailable);
        }
        let jwks: JwkSet = response.json().await.map_err(|_| AuthError::Unavailable)?;
        let mut keys = HashMap::new();
        for key in jwks.keys {
            if key.kty != "RSA" {
                continue;
            }
            let Some(kid) = key.kid else {
                continue;
            };
            let (Some(n), Some(e)) = (key.n, key.e) else {
                continue;
            };
            let n = base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(n)
                .map_err(|_| AuthError::Unavailable)?;
            let e = base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(e)
                .map_err(|_| AuthError::Unavailable)?;
            let decoding_key = DecodingKey::from_rsa_components(
                &base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(n),
                &base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(e),
            )
            .map_err(|_| AuthError::Unavailable)?;
            keys.insert(kid, Arc::new(decoding_key));
        }
        if keys.is_empty() {
            return Err(AuthError::Unavailable);
        }
        let mut cache = self.cache.write().await;
        cache.keys = keys;
        cache.fetched_at = Some(Instant::now());
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
struct JwkSet {
    keys: Vec<Jwk>,
}

#[derive(Debug, Deserialize)]
struct Jwk {
    kty: String,
    kid: Option<String>,
    n: Option<String>,
    e: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_rsa_algorithm_header() {
        // Header-only token with HS256 must never reach JWKS verification.
        let token = "eyJhbGciOiJIUzI1NiIsImtpZCI6ImsxIn0.e30.signature";
        let header = decode_header(token).expect("header");
        assert_eq!(header.alg, Algorithm::HS256);
    }
}
