use serde_json::{json, Value};

const CLERK_API_BASE: &str = "https://api.clerk.com/v1";

#[derive(Debug, thiserror::Error)]
pub enum ClerkApiError {
    #[error("Clerk request failed: {0}")]
    Http(String),
    #[error("Clerk resource not found")]
    NotFound,
    #[error("Clerk rejected the request ({status}): {message}")]
    Status { status: u16, message: String },
    #[error("Clerk returned an invalid response")]
    InvalidResponse,
}

pub struct ClerkClient {
    client: reqwest::Client,
    secret_key: String,
}

impl ClerkClient {
    pub fn new(secret_key: String) -> Result<Self, super::AuthConfigError> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .map_err(|error| super::AuthConfigError::Clerk(error.to_string()))?;
        Ok(Self { client, secret_key })
    }

    async fn get(&self, path: &str) -> Result<Value, ClerkApiError> {
        self.send(reqwest::Method::GET, path, None).await
    }

    async fn send(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, ClerkApiError> {
        let mut request = self
            .client
            .request(method, format!("{CLERK_API_BASE}{path}"))
            .bearer_auth(&self.secret_key)
            .header("Accept", "application/json");
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request
            .send()
            .await
            .map_err(|error| ClerkApiError::Http(error.to_string()))?;
        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Err(ClerkApiError::NotFound);
        }
        let text = response
            .text()
            .await
            .map_err(|error| ClerkApiError::Http(error.to_string()))?;
        if !status.is_success() {
            let message = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|value| {
                    value
                        .get("errors")
                        .and_then(Value::as_array)
                        .and_then(|errors| errors.first())
                        .and_then(|error| error.get("message"))
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned)
                })
                .unwrap_or_else(|| text.chars().take(300).collect());
            return Err(ClerkApiError::Status {
                status: status.as_u16(),
                message,
            });
        }
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&text).map_err(|_| ClerkApiError::InvalidResponse)
    }

    pub async fn get_user(&self, user_id: &str) -> Result<Value, ClerkApiError> {
        self.get(&format!("/users/{user_id}")).await
    }

    pub async fn get_organization(&self, organization_id: &str) -> Result<Value, ClerkApiError> {
        self.get(&format!("/organizations/{organization_id}")).await
    }

    pub async fn get_membership(
        &self,
        organization_id: &str,
        membership_id: &str,
    ) -> Result<Value, ClerkApiError> {
        self.get(&format!(
            "/organizations/{organization_id}/memberships/{membership_id}"
        ))
        .await
    }

    pub async fn list_memberships(
        &self,
        organization_id: &str,
        limit: u32,
        offset: u32,
    ) -> Result<Value, ClerkApiError> {
        self.get(&format!(
            "/organizations/{organization_id}/memberships?limit={limit}&offset={offset}"
        ))
        .await
    }

    pub async fn list_invitations(
        &self,
        organization_id: &str,
        limit: u32,
        offset: u32,
    ) -> Result<Value, ClerkApiError> {
        self.get(&format!(
            "/organizations/{organization_id}/invitations?limit={limit}&offset={offset}"
        ))
        .await
    }

    pub async fn create_invitation(
        &self,
        organization_id: &str,
        email_address: &str,
    ) -> Result<Value, ClerkApiError> {
        self.send(
            reqwest::Method::POST,
            &format!("/organizations/{organization_id}/invitations"),
            Some(json!({
                "email_address": email_address,
                "role": "org:member"
            })),
        )
        .await
    }

    pub async fn revoke_invitation(
        &self,
        organization_id: &str,
        invitation_id: &str,
    ) -> Result<Value, ClerkApiError> {
        self.send(
            reqwest::Method::POST,
            &format!("/organizations/{organization_id}/invitations/{invitation_id}/revoke"),
            Some(json!({})),
        )
        .await
    }

    pub async fn remove_membership(
        &self,
        organization_id: &str,
        membership_id: &str,
    ) -> Result<Value, ClerkApiError> {
        self.send(
            reqwest::Method::DELETE,
            &format!("/organizations/{organization_id}/memberships/{membership_id}"),
            None,
        )
        .await
    }
}
