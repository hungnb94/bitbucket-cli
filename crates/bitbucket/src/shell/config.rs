use serde_json::{Map, Value, ser::PrettyFormatter};
use std::io::Write;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Credentials {
    pub email: String,
    pub api_token: String,
}

#[derive(Debug, PartialEq)]
pub enum AuthState {
    Environment(Credentials),
    File(Credentials),
    LoggedOut,
}

impl AuthState {
    pub fn load() -> Result<Self, String> {
        let variable = |name| std::env::var(name).ok().filter(|value| !value.is_empty());
        if let (Some(email), Some(api_token)) =
            (variable("BITBUCKET_EMAIL"), variable("BITBUCKET_API_TOKEN"))
        {
            return Ok(Self::Environment(Credentials { email, api_token }));
        }
        let saved = read_file()?;
        let field = |name| {
            saved
                .get(name)
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        Ok(match (field("email"), field("apiToken")) {
            (Some(email), Some(api_token)) => Self::File(Credentials { email, api_token }),
            _ => Self::LoggedOut,
        })
    }

    pub fn into_credentials(self) -> Option<Credentials> {
        match self {
            Self::Environment(credentials) | Self::File(credentials) => Some(credentials),
            Self::LoggedOut => None,
        }
    }
}

pub fn path() -> PathBuf {
    std::env::home_dir()
        .unwrap_or_default()
        .join(".config/bitbucket-cli/config.json")
}

fn read_file() -> Result<Map<String, Value>, String> {
    let path = path();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(error) => return Err(format!("Could not read {}: {error}", path.display())),
    };
    serde_json::from_str(&text)
        .map_err(|error| format!("{} is not valid JSON: {error}", path.display()))
}

pub fn save(credentials: &Credentials) -> Result<(), String> {
    let mut fields = read_file()?;
    fields.insert("email".into(), credentials.email.clone().into());
    fields.insert("apiToken".into(), credentials.api_token.clone().into());
    let path = path();
    write_private(&path, &to_tabbed_json(&fields))
        .map_err(|error| format!("Could not write {}: {error}", path.display()))
}

pub fn remove() -> Result<(), String> {
    let path = path();
    std::fs::remove_file(&path)
        .map_err(|error| format!("Could not remove {}: {error}", path.display()))
}

fn to_tabbed_json(fields: &Map<String, Value>) -> Vec<u8> {
    use serde::Serialize;
    let mut json = Vec::new();
    let mut serializer =
        serde_json::Serializer::with_formatter(&mut json, PrettyFormatter::with_indent(b"\t"));
    fields
        .serialize(&mut serializer)
        .expect("a JSON map always serializes");
    json
}

/// The temporary file is created with mode 600, so the token is never readable by others.
fn write_private(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let target = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let folder = target.parent().unwrap_or(&target);
    std::fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.persist(&target)?;
    Ok(())
}
