use super::config::Credentials;
use super::http::{Failure, Http, HttpError, retry_once_after_timeout};
use serde::Deserialize;
use std::time::Duration;

const ACCOUNT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Deserialize)]
pub struct Account {
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub account_id: Option<String>,
}

pub fn fetch_account(credentials: &Credentials) -> Result<Account, String> {
    let http = Http::new(credentials, ACCOUNT_TIMEOUT);
    retry_once_after_timeout(|| http.get("/user")).map_err(explain_account_failure)
}

fn explain_account_failure(failure: Failure) -> String {
    match failure.error {
        HttpError::Status { code: 401, .. } => "401 Unauthorized".into(),
        HttpError::Status { code: 403, .. } => {
            "403 Forbidden: token missing required scopes, check your token scopes".into()
        }
        HttpError::Status { code, .. } => format!("Request failed with status {code}"),
        HttpError::Timeout | HttpError::Connection if failure.retried => {
            "Connection failed after retry. Check your network connection.".into()
        }
        HttpError::Timeout | HttpError::Connection => {
            "Connection failed. Check your network connection.".into()
        }
        HttpError::Other(message) => message,
    }
}
