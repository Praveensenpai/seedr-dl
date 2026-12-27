use crate::config::{load_auth, save_auth, Auth};
use crate::crypto::load_encrypted_credentials;
use anyhow::{bail, Context, Result};
use reqwest::StatusCode;
use serde_json::Value;

use super::{build_seedr_client, SeedrClient, TokenResponse, SEEDR_RESOURCE_URL, SEEDR_TOKEN_URL};

/// Returns true if an HTTP status or Seedr JSON payload indicates expired/invalid auth.
#[must_use]
pub(crate) fn is_auth_error_response(status: StatusCode, body: &str) -> bool {
    if status == StatusCode::UNAUTHORIZED {
        return true;
    }
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return false;
    };
    let err_matches = |field: &str| {
        json.get(field).and_then(Value::as_str).is_some_and(|val| {
            let lower = val.to_ascii_lowercase();
            lower.contains("access_denied")
                || lower.contains("invalid_token")
                || lower.contains("expired_token")
        })
    };
    err_matches("error") || err_matches("reason_phrase")
}

/// Extracts a non-empty Seedr error message from a JSON response body, if present.
#[must_use]
pub(crate) fn extract_api_error(body: &str) -> Option<String> {
    let json = serde_json::from_str::<Value>(body).ok()?;
    if let Some(err) = json.get("error").and_then(Value::as_str) {
        if !err.is_empty() {
            return Some(format!("Seedr error: {err}"));
        }
    }
    if let Some(reason) = json.get("reason_phrase").and_then(Value::as_str) {
        if !reason.is_empty() {
            return Some(format!("Seedr error: {reason}"));
        }
    }
    None
}

impl SeedrClient {
    pub(crate) async fn current_token(&self) -> String {
        self.token.read().await.clone()
    }

    pub(crate) async fn get_authed_text(
        &self,
        build_url: impl Fn(&str) -> String,
    ) -> Result<String> {
        for attempt in 0..2 {
            let tok = self.current_token().await;
            let resp = self.client.get(build_url(&tok)).send().await?;
            let status = resp.status();
            let body = resp.text().await?;
            if attempt == 0 && is_auth_error_response(status, &body) {
                self.refresh_session(&tok).await?;
                continue;
            }
            return validate_http_text(status, body);
        }
        bail!("Seedr GET request failed after session refresh")
    }

    pub(crate) async fn post_authed_text(
        &self,
        build_form: impl Fn(&str) -> Vec<(&'static str, String)>,
    ) -> Result<String> {
        for attempt in 0..2 {
            let tok = self.current_token().await;
            let form = build_form(&tok);
            let resp = self
                .client
                .post(SEEDR_RESOURCE_URL)
                .form(&form)
                .send()
                .await?;
            let status = resp.status();
            let body = resp.text().await?;
            if attempt == 0 && is_auth_error_response(status, &body) {
                self.refresh_session(&tok).await?;
                continue;
            }
            return validate_http_text(status, body);
        }
        bail!("Seedr POST request failed after session refresh")
    }

    /// Exchanges a Seedr OAuth `refresh_token` for a fresh access token.
    ///
    /// # Errors
    /// Returns an error if the request fails or Seedr rejects the refresh token.
    pub async fn refresh_with_token(refresh_token: &str) -> Result<Auth> {
        let client = build_seedr_client(30);
        let params = [
            ("grant_type", "refresh_token"),
            ("client_id", "seedr_chrome"),
            ("refresh_token", refresh_token),
        ];
        let resp = client
            .post(SEEDR_TOKEN_URL)
            .form(&params)
            .send()
            .await
            .context("Failed to connect to Seedr token refresh endpoint")?;

        let data: TokenResponse = resp
            .json()
            .await
            .context("Failed to parse token refresh response")?;
        if let Some(err) = data.error {
            let desc = data.error_description.unwrap_or_default();
            bail!("Seedr token refresh failed: {err} - {desc}");
        }
        let access_token = data
            .access_token
            .filter(|t| !t.is_empty())
            .context("No access token in refresh response")?;
        Ok(Auth {
            access_token,
            refresh_token: data
                .refresh_token
                .filter(|t| !t.is_empty())
                .or_else(|| Some(refresh_token.to_string())),
        })
    }

    /// Refreshes the active session via `refresh_token` or encrypted stored credentials.
    ///
    /// # Errors
    /// Returns an error if neither token refresh nor credential re-login succeeds.
    pub(crate) async fn refresh_session(&self, failed_token: &str) -> Result<()> {
        let _guard = self.refresh_lock.lock().await;
        if *self.token.read().await != failed_token {
            return Ok(());
        }

        let new_auth = self.obtain_fresh_auth().await?;
        save_auth(&new_auth)?;
        *self.token.write().await = new_auth.access_token;
        Ok(())
    }

    async fn try_refresh_saved_token() -> Option<Auth> {
        let existing = load_auth().ok()??;
        let rt = existing.refresh_token.filter(|s| !s.is_empty())?;
        Self::refresh_with_token(&rt).await.ok()
    }

    async fn obtain_fresh_auth(&self) -> Result<Auth> {
        if let Some(refreshed) = Self::try_refresh_saved_token().await {
            return Ok(refreshed);
        }
        let Some(creds) = load_encrypted_credentials()? else {
            bail!(
                "Seedr session expired (access_denied) and no saved encrypted credentials exist; run 'seedr-dl auth'"
            );
        };
        Self::login(&creds.email, &creds.password).await
    }
}

fn validate_http_text(status: StatusCode, body: String) -> Result<String> {
    if !status.is_success() {
        if let Some(msg) = extract_api_error(&body) {
            bail!("{msg}");
        }
        bail!("Seedr API returned HTTP {status}: {body}");
    }
    Ok(body)
}
