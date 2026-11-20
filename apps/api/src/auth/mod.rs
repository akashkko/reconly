pub mod clerk_api;
pub mod context;
pub mod jwt;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::config::Config;

use self::clerk_api::ClerkClient;
use self::jwt::ClerkVerifier;

pub const LEGACY_ORGANIZATION_ID: Uuid = Uuid::from_u128(1);

#[derive(Clone)]
pub enum AuthMode {
    Clerk,
    Disabled,
    Test,
}

#[derive(Clone)]
pub struct OpsTokens {
    current: Option<[u8; 32]>,
    previous: Option<[u8; 32]>,
}

impl OpsTokens {
    pub fn from_env(current: Option<String>, previous: Option<String>) -> Self {
        Self {
            current: current.as_deref().and_then(hash_token),
            previous: previous.as_deref().and_then(hash_token),
        }
    }

    pub fn enabled(&self) -> bool {
        self.current.is_some()
    }

    pub fn verify(&self, token: &str) -> bool {
        let Some(candidate) = hash_token(token) else {
            return false;
        };
        self.current
            .as_ref()
            .is_some_and(|expected| bool::from(expected.ct_eq(&candidate)))
            || self
                .previous
                .as_ref()
                .is_some_and(|expected| bool::from(expected.ct_eq(&candidate)))
    }
}

fn hash_token(token: &str) -> Option<[u8; 32]> {
    let trimmed = token.trim();
    if trimmed.len() < 32 {
        return None;
    }
    Some(Sha256::digest(trimmed.as_bytes()).into())
}

#[derive(Clone)]
pub struct AuthState {
    pub mode: AuthMode,
    pub verifier: Option<Arc<ClerkVerifier>>,
    pub clerk: Option<Arc<ClerkClient>>,
    pub ops: OpsTokens,
    pub payload_key: Option<[u8; 32]>,
    pub docs_enabled: bool,
    pub maintenance: bool,
    pub test_organization_id: Uuid,
    pub test_role: String,
    pub legacy_clerk_org_id: Option<String>,
    pub webhook_secret: Option<String>,
    pub ops_rate: Arc<Mutex<HashMap<String, (Instant, u32)>>>,
}

impl AuthState {
    pub fn clerk_webhook_secret(&self) -> Option<&str> {
        self.webhook_secret.as_deref()
    }

    pub fn ops_rate_allow(&self, key: &str) -> bool {
        let Ok(mut rate) = self.ops_rate.lock() else {
            return false;
        };
        let now = Instant::now();
        let entry = rate.entry(key.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) >= Duration::from_secs(60) {
            *entry = (now, 0);
        }
        if entry.1 >= 10 {
            return false;
        }
        entry.1 += 1;
        true
    }
}

fn new_ops_rate() -> Arc<Mutex<HashMap<String, (Instant, u32)>>> {
    Arc::new(Mutex::new(HashMap::new()))
}

impl AuthState {
    pub fn from_config(config: &Config) -> Result<Self, AuthConfigError> {
        if cfg!(feature = "auth-test-mode") && config.auth_test_mode {
            return Ok(Self::test());
        }
        let mode = match (&config.clerk_issuer, &config.clerk_secret_key) {
            (Some(issuer), Some(secret_key)) => {
                let jwks_url = config.clerk_jwks_url.clone().unwrap_or_else(|| {
                    format!("{}/.well-known/jwks.json", issuer.trim_end_matches('/'))
                });
                let verifier = ClerkVerifier::new(
                    issuer.clone(),
                    jwks_url,
                    config.clerk_authorized_parties.clone(),
                    config.clerk_audience.clone(),
                )?;
                let clerk = ClerkClient::new(secret_key.clone())?;
                return Ok(Self {
                    mode: AuthMode::Clerk,
                    verifier: Some(Arc::new(verifier)),
                    clerk: Some(Arc::new(clerk)),
                    ops: OpsTokens::from_env(
                        config.ops_admin_token.clone(),
                        config.ops_previous_token.clone(),
                    ),
                    payload_key: parse_payload_key(config.webhook_payload_key.as_deref())?,
                    docs_enabled: config.api_docs_enabled,
                    maintenance: config.maintenance_mode,
                    test_organization_id: LEGACY_ORGANIZATION_ID,
                    test_role: "OWNER".to_string(),
                    legacy_clerk_org_id: config.legacy_clerk_org_id.clone(),
                    webhook_secret: config.clerk_webhook_secret.clone(),
                    ops_rate: new_ops_rate(),
                });
            }
            _ => AuthMode::Disabled,
        };

        Ok(Self {
            mode,
            verifier: None,
            clerk: None,
            ops: OpsTokens::from_env(
                config.ops_admin_token.clone(),
                config.ops_previous_token.clone(),
            ),
            payload_key: parse_payload_key(config.webhook_payload_key.as_deref())?,
            docs_enabled: config.api_docs_enabled,
            maintenance: config.maintenance_mode,
            test_organization_id: LEGACY_ORGANIZATION_ID,
            test_role: "OWNER".to_string(),
            legacy_clerk_org_id: config.legacy_clerk_org_id.clone(),
            webhook_secret: config.clerk_webhook_secret.clone(),
            ops_rate: new_ops_rate(),
        })
    }

    pub fn test() -> Self {
        Self {
            mode: AuthMode::Test,
            verifier: None,
            clerk: None,
            ops: OpsTokens::from_env(
                Some("test-ops-token-32-characters-123456".to_string()),
                None,
            ),
            payload_key: None,
            docs_enabled: false,
            maintenance: false,
            test_organization_id: LEGACY_ORGANIZATION_ID,
            test_role: "OWNER".to_string(),
            legacy_clerk_org_id: None,
            webhook_secret: Some("whsec_dGVzdC1zZWNyZXQ=".to_string()),
            ops_rate: new_ops_rate(),
        }
    }

    pub fn test_for_organization(organization_id: Uuid) -> Self {
        let mut state = Self::test();
        state.test_organization_id = organization_id;
        state
    }

    pub fn test_with_role(role: &str) -> Self {
        let mut state = Self::test();
        state.test_role = role.to_string();
        state
    }

    pub fn disabled() -> Self {
        Self {
            mode: AuthMode::Disabled,
            verifier: None,
            clerk: None,
            ops: OpsTokens::from_env(None, None),
            payload_key: None,
            docs_enabled: false,
            maintenance: false,
            test_organization_id: LEGACY_ORGANIZATION_ID,
            test_role: "OWNER".to_string(),
            legacy_clerk_org_id: None,
            webhook_secret: None,
            ops_rate: new_ops_rate(),
        }
    }
}

fn parse_payload_key(raw: Option<&str>) -> Result<Option<[u8; 32]>, AuthConfigError> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(raw)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(raw))
        .map_err(|_| AuthConfigError::InvalidPayloadKey)?;
    let key: [u8; 32] = decoded
        .try_into()
        .map_err(|_| AuthConfigError::InvalidPayloadKey)?;
    Ok(Some(key))
}

#[derive(Debug, thiserror::Error)]
pub enum AuthConfigError {
    #[error("invalid Clerk configuration: {0}")]
    Clerk(String),
    #[error("WEBHOOK_PAYLOAD_ENCRYPTION_KEY must be a base64-encoded 32-byte key")]
    InvalidPayloadKey,
}

pub fn permissions_for(role: &str) -> Vec<&'static str> {
    let all = [
        "organization.read",
        "organization.update",
        "members.read",
        "members.invite",
        "members.remove",
        "roles.manage",
        "audit.read",
        "imports.read",
        "imports.create",
        "templates.manage",
        "reconciliations.read",
        "reconciliations.create",
        "exceptions.read",
        "exceptions.investigate",
        "exceptions.resolve",
        "exceptions.escalate",
        "reports.read",
        "analytics.read",
        "reports.export",
    ];
    match role {
        "OWNER" => all.to_vec(),
        "ADMIN" => all
            .iter()
            .copied()
            .filter(|permission| *permission != "roles.manage")
            .collect(),
        "FINANCE_MANAGER" => vec![
            "organization.read",
            "members.read",
            "imports.read",
            "reconciliations.read",
            "exceptions.read",
            "exceptions.investigate",
            "exceptions.resolve",
            "exceptions.escalate",
            "reports.read",
            "analytics.read",
            "reports.export",
        ],
        "FINANCE_EXECUTIVE" => vec![
            "organization.read",
            "imports.read",
            "imports.create",
            "templates.manage",
            "reconciliations.read",
            "reconciliations.create",
            "exceptions.read",
            "exceptions.investigate",
            "reports.read",
            "analytics.read",
        ],
        "VIEWER" => vec![
            "organization.read",
            "imports.read",
            "reconciliations.read",
            "exceptions.read",
            "reports.read",
            "analytics.read",
        ],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod permission_tests {
    use super::permissions_for;

    #[test]
    fn role_matrix_matches_the_phase_4_defaults() {
        let manager = permissions_for("FINANCE_MANAGER");
        assert!(!manager.contains(&"imports.create"));
        assert!(!manager.contains(&"reconciliations.create"));
        assert!(manager.contains(&"exceptions.resolve"));
        assert!(manager.contains(&"reports.export"));

        let executive = permissions_for("FINANCE_EXECUTIVE");
        assert!(executive.contains(&"imports.create"));
        assert!(!executive.contains(&"exceptions.resolve"));
        assert!(!executive.contains(&"reports.export"));

        let viewer = permissions_for("VIEWER");
        assert!(!viewer.contains(&"members.read"));
        assert!(!viewer.contains(&"reports.export"));
        assert!(viewer.contains(&"reports.read"));
    }
}
