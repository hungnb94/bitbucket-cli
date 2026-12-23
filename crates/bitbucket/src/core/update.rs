use super::js_compat;
use super::pull_request::PullRequest;
use super::reviewers::Reviewer;
use super::style::Style;

const SUMMARY_LENGTH: usize = 80;

#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    pub title: Option<String>,
    pub description: Option<String>,
    pub reviewers: Option<Vec<Reviewer>>,
}

impl Changes {
    pub fn between(current: &PullRequest, title: Option<&str>, description: Option<&str>) -> Self {
        let changed = |new: Option<&str>, old: &str| {
            new.map(str::trim)
                .filter(|new| *new != old)
                .map(str::to_owned)
        };
        Self {
            title: changed(title, &current.title),
            description: changed(description, &current.description),
            reviewers: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn summary(&self, current: &PullRequest, added: &[Reviewer], style: Style) -> String {
        let mut lines = vec![String::new()];
        if let Some(title) = &self.title {
            lines.push(format!(
                "  Title:       {} → {title}",
                style.dim(&current.title)
            ));
        }
        if let Some(description) = &self.description {
            lines.push(format!(
                "  Description: {} → {}",
                style.dim(&shorten(or_none(&current.description))),
                shorten(or_none(description)),
            ));
        }
        if !added.is_empty() {
            let names: Vec<String> = added.iter().map(|r| format!("+ {}", r.label())).collect();
            lines.push(format!("  Reviewers:   {}", names.join(", ")));
        }
        lines.push(String::new());
        lines.join("\n")
    }
}

pub fn or_none(text: &str) -> &str {
    if text.is_empty() { "(none)" } else { text }
}

fn shorten(text: &str) -> String {
    if js_compat::length(text) > SUMMARY_LENGTH {
        format!("{}…", js_compat::take(text, SUMMARY_LENGTH))
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::pull_request::sample;

    const PLAIN: Style = Style { colored: false };

    #[test]
    fn unchanged_values_are_no_change() {
        let current = sample("Old");
        assert!(Changes::between(&current, None, None).is_empty());
        assert!(Changes::between(&current, Some(" Old "), Some("")).is_empty());
    }

    #[test]
    fn a_description_can_be_cleared() {
        let mut current = sample("Old");
        current.description = "text".into();
        let changes = Changes::between(&current, None, Some(""));
        assert_eq!(changes.description.as_deref(), Some(""));
        assert_eq!(
            changes.summary(&current, &[], PLAIN),
            "\n  Description: text → (none)\n"
        );
    }

    #[test]
    fn summary_shortens_long_descriptions_and_names_reviewers() {
        let current = sample("Old");
        let changes = Changes::between(&current, Some("New"), Some(&"d".repeat(81)));
        let added = [Reviewer {
            display_name: Some("An".into()),
            ..Reviewer::default()
        }];
        assert_eq!(
            changes.summary(&current, &added, PLAIN),
            format!(
                "\n  Title:       Old → New\n  Description: (none) → {}…\n  Reviewers:   + An\n",
                "d".repeat(80)
            )
        );
    }
}
