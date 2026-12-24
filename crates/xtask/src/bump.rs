use regex_lite::Regex;
use serde_json::Value;
use std::fmt;

pub type Version = (u64, u64, u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Bump {
    Patch,
    Minor,
    Major,
}

pub const BUMPS: [Bump; 3] = [Bump::Patch, Bump::Minor, Bump::Major];

impl fmt::Display for Bump {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(match self {
            Self::Patch => "patch",
            Self::Minor => "minor",
            Self::Major => "major",
        })
    }
}

/// The bump a change asks for. `None` means that it needs no release.
#[derive(Debug, PartialEq)]
pub struct Suggestion {
    pub bump: Option<Bump>,
    pub reason: String,
}

pub fn parse_version(text: &str) -> Option<Version> {
    let mut parts = text.trim().split('.').map(|part| {
        let is_number = !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
        is_number.then(|| part.parse().ok()).flatten()
    });
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

pub fn show((major, minor, patch): Version) -> String {
    format!("{major}.{minor}.{patch}")
}

pub fn next((major, minor, patch): Version, bump: Bump) -> Version {
    match bump {
        Bump::Major => (major + 1, 0, 0),
        Bump::Minor => (major, minor + 1, 0),
        Bump::Patch => (major, minor, patch + 1),
    }
}

/// Labels come from GitHub as a JSON list, or by hand as comma-separated text.
pub fn parse_labels(raw: &str) -> Vec<String> {
    let listed = match serde_json::from_str(raw) {
        Ok(Value::Array(labels)) => labels
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => raw.split(',').map(str::to_owned).collect::<Vec<_>>(),
    };
    listed
        .iter()
        .map(|label| label.trim().to_owned())
        .filter(|label| !label.is_empty())
        .collect()
}

pub fn suggest(title: &str, body: &str, labels: &[String]) -> Result<Suggestion, String> {
    let is_skip =
        |label: &&String| ["skip-release", "no-release"].contains(&label.to_lowercase().as_str());
    if let Some(label) = labels.iter().find(is_skip) {
        return Ok(suggestion(None, format!("PR label '{label}'")));
    }
    let title = title.trim();
    let captures = Regex::new(r"^([a-zA-Z0-9_-]+)(?:\([^)]+\))?(!)?:\s*.+$")
        .expect("the title pattern is valid")
        .captures(title)
        .ok_or_else(|| {
            format!("PR title '{title}' does not follow Conventional Commits '<type>(<scope>): <description>'.")
        })?;
    let kind = captures[1].to_lowercase();
    if captures.get(2).is_some() {
        return Ok(suggestion(Some(Bump::Major), "'!' in PR title".into()));
    }
    let has_footer = body
        .lines()
        .any(|line| line.starts_with("BREAKING CHANGE:") || line.starts_with("BREAKING-CHANGE:"));
    if has_footer {
        let reason = "BREAKING CHANGE footer in PR body".into();
        return Ok(suggestion(Some(Bump::Major), reason));
    }
    match kind.as_str() {
        "feat" => Ok(suggestion(Some(Bump::Minor), format!("type '{kind}'"))),
        "fix" | "perf" | "refactor" | "revert" => {
            Ok(suggestion(Some(Bump::Patch), format!("type '{kind}'")))
        }
        "docs" | "chore" | "ci" | "test" | "style" | "build" => {
            Ok(suggestion(None, format!("type '{kind}' does not release")))
        }
        _ => Err(format!("Unknown Conventional Commits type '{kind}'.")),
    }
}

fn suggestion(bump: Option<Bump>, reason: String) -> Suggestion {
    Suggestion { bump, reason }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bump_of(title: &str, body: &str, labels: &str) -> Option<Bump> {
        suggest(title, body, &parse_labels(labels)).unwrap().bump
    }

    #[test]
    fn title_type_decides_the_bump() {
        for (title, bump) in [
            ("feat(pr): add reviewers", Some(Bump::Minor)),
            ("fix: handle 403", Some(Bump::Patch)),
            ("refactor: split modules", Some(Bump::Patch)),
            ("docs: update README", None),
            ("ci: add release workflow", None),
            ("feat!: drop node 20", Some(Bump::Major)),
            ("fix(api)!: drop field", Some(Bump::Major)),
        ] {
            assert_eq!(bump_of(title, "", ""), bump, "{title}");
        }
    }

    #[test]
    fn breaking_footer_counts_only_at_the_start_of_a_line() {
        let footer = "Text\n\nBREAKING CHANGE: removed flag";
        assert_eq!(bump_of("fix: x", footer, ""), Some(Bump::Major));
        let sentence = "This is not a BREAKING CHANGE: old flags still work.";
        assert_eq!(bump_of("feat: x", sentence, ""), Some(Bump::Minor));
    }

    #[test]
    fn skip_labels_win() {
        assert_eq!(bump_of("feat: x", "", r#"["skip-release"]"#), None);
        assert_eq!(bump_of("feat: x", "", "bug, No-Release"), None);
        assert_eq!(bump_of("feat: x", "", "[]"), Some(Bump::Minor));
    }

    #[test]
    fn other_titles_are_errors() {
        assert!(
            suggest("Add reviewers", "", &[])
                .unwrap_err()
                .contains("Conventional Commits")
        );
        assert!(suggest("oops: x", "", &[]).unwrap_err().contains("Unknown"));
    }

    #[test]
    fn versions_are_three_plain_numbers() {
        assert_eq!(parse_version(" 1.20.3\n"), Some((1, 20, 3)));
        for text in [
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "+1.2.3",
            "2.0.0-beta",
            "",
            "v1.2.3",
        ] {
            assert_eq!(parse_version(text), None, "{text:?}");
        }
    }
}
