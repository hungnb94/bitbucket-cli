use super::reviewers::Reviewer;
use serde::{Deserialize, Deserializer};

#[derive(Clone, Debug, Deserialize)]
pub struct User {
    pub display_name: String,
    pub uuid: Option<String>,
    pub account_id: Option<String>,
}

impl User {
    pub fn into_reviewer(self) -> Reviewer {
        Reviewer {
            uuid: self.uuid,
            account_id: self.account_id,
            display_name: Some(self.display_name),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Participant {
    pub user: User,
    #[serde(default)]
    pub approved: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Branch {
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Endpoint {
    pub branch: Branch,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PullRequest {
    pub id: i64,
    pub title: String,
    pub author: User,
    pub state: String,
    pub updated_on: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub description: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub reviewers: Vec<User>,
    pub participants: Option<Vec<Participant>>,
    pub source: Endpoint,
    pub destination: Endpoint,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DiffStat {
    pub additions: i64,
    pub deletions: i64,
    pub files_changed: usize,
}

fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

#[cfg(test)]
pub fn sample(title: &str) -> PullRequest {
    serde_json::from_value(serde_json::json!({
        "id": 42,
        "title": title,
        "author": {"display_name": "Lan", "uuid": "{author}"},
        "state": "OPEN",
        "updated_on": "2024-01-01T00:00:00.000000+00:00",
        "description": null,
        "source": {"branch": {"name": "dev"}},
        "destination": {"branch": {"name": "main"}},
    }))
    .unwrap()
}
