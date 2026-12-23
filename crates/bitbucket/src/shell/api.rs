use super::config::Credentials;
use super::http::{Failure, Http, HttpError, encode, retry_once_after_timeout};
use crate::core::pull_request::{DiffStat, PullRequest, User};
use crate::core::remote_url::Repository;
use crate::core::reviewers::Reviewer;
use crate::core::update::Changes;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::time::Duration;
use ureq::http::Method;

const ACCOUNT_TIMEOUT: Duration = Duration::from_secs(10);
const TIMEOUT: Duration = Duration::from_secs(15);
const MAX_REVIEWER_PAGES: usize = 10;
const ALL_STATES: &str = r#"state IN ("OPEN", "MERGED", "DECLINED", "SUPERSEDED")"#;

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

#[derive(Debug, Deserialize)]
struct Page<T> {
    values: Vec<T>,
    next: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DiffStatEntry {
    #[serde(default)]
    lines_added: i64,
    #[serde(default)]
    lines_removed: i64,
}

#[derive(Debug, Deserialize)]
struct DefaultReviewer {
    user: User,
}

#[derive(Debug, Deserialize)]
struct Href {
    href: String,
}

#[derive(Debug, Deserialize)]
struct Links {
    html: Href,
}

#[derive(Debug, Deserialize)]
struct SavedResponse {
    id: i64,
    links: Links,
}

#[derive(Debug)]
pub struct SavedPullRequest {
    pub id: i64,
    pub url: String,
}

#[derive(Debug)]
pub struct InlinePosition<'a> {
    pub path: &'a str,
    pub line: i64,
}

#[derive(Debug)]
pub struct NewPullRequest<'a> {
    pub title: &'a str,
    pub source: &'a str,
    pub target: &'a str,
    pub description: Option<&'a str>,
    pub reviewers: &'a [Reviewer],
}

#[derive(Debug, PartialEq)]
pub enum UserError {
    Forbidden(String),
    Other(String),
}

impl UserError {
    pub fn into_message(self) -> String {
        match self {
            Self::Forbidden(message) | Self::Other(message) => message,
        }
    }
}

/// The pull request API of one repository.
pub struct PullRequests {
    http: Http,
    root: String,
}

impl PullRequests {
    pub fn new(credentials: &Credentials, repository: &Repository) -> Self {
        Self {
            http: Http::new(credentials, TIMEOUT),
            root: format!(
                "/repositories/{}/{}",
                encode(&repository.workspace),
                encode(&repository.repo)
            ),
        }
    }

    /// `state` is an upper-case Bitbucket state, or `None` for every state.
    pub fn list(&self, state: Option<&str>, limit: i64) -> Result<Vec<PullRequest>, String> {
        let filter = match state {
            Some(state) => format!("state={state}"),
            None => format!("q={}", encode(ALL_STATES)),
        };
        let path = format!("{}/pullrequests?pagelen={limit}&{filter}", self.root);
        self.request(None, || self.http.get::<Page<PullRequest>>(&path))
            .map(|page| page.values)
    }

    pub fn get(&self, id: i64) -> Result<PullRequest, String> {
        self.request(Some(id), || self.http.get(&self.path(id, "")))
    }

    pub fn diff_stat(&self, id: i64) -> Result<DiffStat, String> {
        let path = self.path(id, "/diffstat?pagelen=2000");
        let page: Page<DiffStatEntry> = self.request(Some(id), || self.http.get(&path))?;
        Ok(DiffStat {
            additions: page.values.iter().map(|entry| entry.lines_added).sum(),
            deletions: page.values.iter().map(|entry| entry.lines_removed).sum(),
            files_changed: page.values.len(),
        })
    }

    pub fn diff(&self, id: i64) -> Result<String, String> {
        self.request(Some(id), || {
            self.http
                .send(Method::GET, &self.path(id, "/diff"), None)
                .map_err(without_detail)
        })
    }

    pub fn approve(&self, id: i64) -> Result<(), String> {
        self.post(id, "/approve", None)
    }

    pub fn decline(&self, id: i64) -> Result<(), String> {
        self.post(id, "/decline", None)
    }

    pub fn comment(
        &self,
        id: i64,
        message: &str,
        inline: Option<&InlinePosition>,
    ) -> Result<(), String> {
        let mut body = json!({"content": {"raw": message}});
        if let Some(position) = inline {
            body["inline"] = json!({"path": position.path, "to": position.line});
        }
        self.post(id, "/comments", Some(&body))
    }

    pub fn create(&self, new: &NewPullRequest) -> Result<SavedPullRequest, String> {
        let mut body = json!({
            "title": new.title,
            "source": {"branch": {"name": new.source}},
            "destination": {"branch": {"name": new.target}},
        });
        if let Some(description) = new.description {
            body["description"] = description.into();
        }
        if !new.reviewers.is_empty() {
            body["reviewers"] = reviewer_ids(new.reviewers);
        }
        let path = format!("{}/pullrequests", self.root);
        self.request(None, || {
            self.save(Method::POST, &path, &body)
                .map_err(|error| match error {
                    HttpError::Status { code: 409, .. } => {
                        HttpError::Other("A PR already exists for this branch.".into())
                    }
                    other => other,
                })
        })
    }

    /// Bitbucket needs the title in every update, even when it stays the same.
    pub fn update(
        &self,
        id: i64,
        current: &PullRequest,
        changes: &Changes,
    ) -> Result<String, String> {
        let title = changes.title.as_ref().unwrap_or(&current.title);
        let mut body = Map::from_iter([("title".to_owned(), json!(title))]);
        if let Some(description) = &changes.description {
            body.insert("description".into(), json!(description));
        }
        if let Some(reviewers) = &changes.reviewers {
            body.insert("reviewers".into(), reviewer_ids(reviewers));
        }
        let path = self.path(id, "");
        let body = Value::Object(body);
        self.request(Some(id), || self.save(Method::PUT, &path, &body))
            .map(|saved| saved.url)
    }

    pub fn default_reviewers(&self) -> Result<Vec<Reviewer>, String> {
        let first = format!("{}/effective-default-reviewers?pagelen=100", self.root);
        self.request(None, || {
            let mut reviewers = Vec::new();
            let mut next = Some(first.clone());
            for _ in 0..MAX_REVIEWER_PAGES {
                let Some(url) = next else { break };
                let page: Page<DefaultReviewer> = self.http.get(&url)?;
                reviewers.extend(
                    page.values
                        .into_iter()
                        .map(|entry| entry.user.into_reviewer()),
                );
                next = page.next.filter(|url| !url.is_empty());
            }
            if next.is_some() {
                return Err(HttpError::Other(
                    "Too many pages of default reviewers.".into(),
                ));
            }
            Ok(reviewers)
        })
    }

    pub fn current_user(&self) -> Result<Reviewer, UserError> {
        retry_once_after_timeout(|| self.http.get::<User>("/user"))
            .map(User::into_reviewer)
            .map_err(|failure| {
                let forbidden = matches!(failure.error, HttpError::Status { code: 403, .. });
                let message = explain(failure, None);
                if forbidden {
                    UserError::Forbidden(message)
                } else {
                    UserError::Other(message)
                }
            })
    }

    fn path(&self, id: i64, rest: &str) -> String {
        format!("{}/pullrequests/{id}{rest}", self.root)
    }

    fn post(&self, id: i64, action: &str, body: Option<&Value>) -> Result<(), String> {
        let path = self.path(id, action);
        self.request(Some(id), || self.http.send(Method::POST, &path, body))
            .map(drop)
    }

    fn save(
        &self,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Result<SavedPullRequest, HttpError> {
        let saved: SavedResponse = self.http.json(method, path, Some(body))?;
        if saved.id == 0 || saved.links.html.href.is_empty() {
            return Err(HttpError::unexpected_response());
        }
        Ok(SavedPullRequest {
            id: saved.id,
            url: saved.links.html.href,
        })
    }

    fn request<T>(
        &self,
        id: Option<i64>,
        request: impl FnMut() -> Result<T, HttpError>,
    ) -> Result<T, String> {
        retry_once_after_timeout(request).map_err(|failure| explain(failure, id))
    }
}

fn explain(failure: Failure, id: Option<i64>) -> String {
    match failure.error {
        HttpError::Status { code: 401, .. } => "401 Unauthorized".into(),
        HttpError::Status { code: 403, .. } => {
            "403 Forbidden: token missing required scopes.".into()
        }
        HttpError::Status { code: 404, .. } => match id {
            Some(id) => format!("PR #{id} not found."),
            None => "Not found.".into(),
        },
        HttpError::Status {
            code,
            detail: Some(detail),
        } => format!("{code}: {detail}"),
        HttpError::Status { code, detail: None } => format!("Request failed with status {code}"),
        HttpError::Timeout | HttpError::Connection if failure.retried => {
            "Connection failed after retry.".into()
        }
        HttpError::Timeout | HttpError::Connection => {
            "Connection failed. Check your network connection.".into()
        }
        HttpError::Other(message) => message,
    }
}

fn without_detail(error: HttpError) -> HttpError {
    match error {
        HttpError::Status { code, .. } => HttpError::Status { code, detail: None },
        other => other,
    }
}

fn reviewer_ids(reviewers: &[Reviewer]) -> Value {
    reviewers
        .iter()
        .map(|reviewer| match &reviewer.uuid {
            Some(uuid) => json!({ "uuid": uuid }),
            None => json!({ "account_id": reviewer.account_id }),
        })
        .collect()
}
