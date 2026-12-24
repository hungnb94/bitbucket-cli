use super::config::Credentials;
use base64::{Engine, prelude::BASE64_STANDARD};
use regex_lite::Regex;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::time::Duration;
use ureq::config::RedirectAuthHeaders;
use ureq::http::{Method, Request, Response};
use ureq::{Agent, Body};

const BITBUCKET_CLOUD_URL: &str = "https://api.bitbucket.org/2.0";
const LOOPBACK_URL: &str = r"^http://127\.0\.0\.1:[0-9]+(?:/[\w./-]*)?$";
const UNEXPECTED_RESPONSE: &str = "Unexpected response from Bitbucket API.";

#[derive(Debug, PartialEq)]
pub enum HttpError {
    Timeout,
    Connection,
    Status { code: u16, detail: Option<String> },
    Other(String),
}

impl HttpError {
    pub fn unexpected_response() -> Self {
        Self::Other(UNEXPECTED_RESPONSE.into())
    }
}

/// The last error of a request, and whether a timeout already caused one retry.
#[derive(Debug, PartialEq)]
pub struct Failure {
    pub error: HttpError,
    pub retried: bool,
}

pub fn retry_once_after_timeout<T>(
    mut request: impl FnMut() -> Result<T, HttpError>,
) -> Result<T, Failure> {
    match request() {
        Err(HttpError::Timeout) => request().map_err(|error| Failure {
            error,
            retried: true,
        }),
        result => result.map_err(|error| Failure {
            error,
            retried: false,
        }),
    }
}

pub struct Http {
    agent: Agent,
    base_url: Result<String, String>,
    authorization: String,
}

impl Http {
    pub fn new(credentials: &Credentials, timeout: Duration) -> Self {
        let config = Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .redirect_auth_headers(RedirectAuthHeaders::SameHost)
            .user_agent(concat!("bitbucket-cli/", env!("CARGO_PKG_VERSION")))
            .build();
        let pair = format!("{}:{}", credentials.email, credentials.api_token);
        Self {
            agent: config.new_agent(),
            base_url: base_url(std::env::var("BITBUCKET_API_URL").ok()),
            authorization: format!("Basic {}", BASE64_STANDARD.encode(pair)),
        }
    }

    pub fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, HttpError> {
        self.json(Method::GET, path, None)
    }

    pub fn json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<T, HttpError> {
        let text = self.send(method, path, body)?;
        serde_json::from_str(&text).map_err(|_| HttpError::unexpected_response())
    }

    /// `path` is relative to the API root, or a full URL from a `next` link.
    pub fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<String, HttpError> {
        let base_url = self
            .base_url
            .as_ref()
            .map_err(|e| HttpError::Other(e.clone()))?;
        let url = if path.starts_with('/') {
            format!("{base_url}{path}")
        } else {
            path.to_owned()
        };
        let request = Request::builder()
            .method(&method)
            .uri(url)
            .header("authorization", &self.authorization)
            .header("accept", "application/json, text/plain, */*");
        let invalid = |error: ureq::http::Error| HttpError::Other(error.to_string());
        let response = match body {
            Some(json) => self.agent.run(
                request
                    .header("content-type", "application/json")
                    .body(json.to_string())
                    .map_err(invalid)?,
            ),
            None if method == Method::GET => self.agent.run(request.body(()).map_err(invalid)?),
            None => self.agent.run(request.body("").map_err(invalid)?),
        };
        read(response.map_err(classify)?)
    }
}

fn read(mut response: Response<Body>) -> Result<String, HttpError> {
    let code = response.status().as_u16();
    let bytes = response
        .body_mut()
        .with_config()
        .limit(u64::MAX)
        .read_to_vec()
        .map_err(classify)?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    if (200..300).contains(&code) {
        return Ok(text);
    }
    let detail = serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|body| body.pointer("/error/message")?.as_str().map(str::to_owned))
        .filter(|message| !message.is_empty());
    Err(HttpError::Status { code, detail })
}

fn classify(error: ureq::Error) -> HttpError {
    match error {
        ureq::Error::Timeout(_) => HttpError::Timeout,
        ureq::Error::Io(error) if error.kind() == std::io::ErrorKind::TimedOut => {
            HttpError::Timeout
        }
        _ => HttpError::Connection,
    }
}

/// The override exists for tests. It only accepts this machine, so it cannot leak a token.
fn base_url(override_url: Option<String>) -> Result<String, String> {
    let Some(url) = override_url.filter(|url| !url.is_empty()) else {
        return Ok(BITBUCKET_CLOUD_URL.into());
    };
    let is_loopback = Regex::new(LOOPBACK_URL)
        .expect("the loopback pattern is valid")
        .is_match(&url);
    if is_loopback {
        Ok(url)
    } else {
        Err("BITBUCKET_API_URL must look like http://127.0.0.1:<port>/<path>.".into())
    }
}

pub fn encode(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(byte.into());
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_timeout_is_retried_and_only_once() {
        let mut calls = 0;
        let failure = retry_once_after_timeout::<()>(|| {
            calls += 1;
            Err(HttpError::Timeout)
        });
        assert_eq!((calls, failure.unwrap_err().retried), (2, true));

        calls = 0;
        let failure = retry_once_after_timeout::<()>(|| {
            calls += 1;
            Err(HttpError::Connection)
        });
        assert_eq!((calls, failure.unwrap_err().retried), (1, false));
    }

    #[test]
    fn base_url_only_accepts_loopback() {
        assert_eq!(base_url(None).unwrap(), BITBUCKET_CLOUD_URL);
        assert_eq!(base_url(Some(String::new())).unwrap(), BITBUCKET_CLOUD_URL);
        assert!(base_url(Some("http://127.0.0.1:80/2.0".into())).is_ok());
        for url in [
            "https://evil.example/2.0",
            "http://127.0.0.1:80@evil.example/2.0",
            "http://127.0.0.1.evil.example:80/2.0",
            "http://127.0.0.1/2.0",
        ] {
            assert!(base_url(Some(url.into())).is_err(), "{url}");
        }
    }

    #[test]
    fn encode_escapes_everything_outside_a_path_segment() {
        assert_eq!(encode("a b/{c}?é"), "a%20b%2F%7Bc%7D%3F%C3%A9");
        assert_eq!(encode("shop-1.x_y~"), "shop-1.x_y~");
    }
}
