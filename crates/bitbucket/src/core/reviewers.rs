use regex_lite::Regex;

const UUID: &str = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reviewer {
    pub uuid: Option<String>,
    pub account_id: Option<String>,
    pub display_name: Option<String>,
}

impl Reviewer {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let value = raw.trim();
        if value.is_empty() {
            return Err("Reviewer ID cannot be empty.".into());
        }
        if matches(&format!(r"\{{{UUID}\}}"), value) {
            return Ok(Self::with_uuid(value.to_lowercase()));
        }
        if matches(UUID, value) {
            return Ok(Self::with_uuid(format!("{{{}}}", value.to_lowercase())));
        }
        if matches(&format!(r"[0-9a-f]{{24}}|[0-9]+:{UUID}"), value) {
            return Ok(Self {
                account_id: Some(value.to_owned()),
                ..Self::default()
            });
        }
        Err(format!(
            "Invalid reviewer ID \"{value}\". Use a uuid or an account_id."
        ))
    }

    fn with_uuid(uuid: String) -> Self {
        Self {
            uuid: Some(uuid),
            ..Self::default()
        }
    }

    pub fn label(&self) -> &str {
        self.display_name
            .as_deref()
            .or(self.uuid.as_deref())
            .or(self.account_id.as_deref())
            .unwrap_or("(unknown)")
    }

    pub fn is_same_person(&self, other: &Self) -> bool {
        (self.uuid.is_some() && self.uuid == other.uuid)
            || (self.account_id.is_some() && self.account_id == other.account_id)
    }

    fn absorb(&mut self, newer: Self) {
        self.uuid = newer.uuid.or(self.uuid.take());
        self.account_id = newer.account_id.or(self.account_id.take());
        self.display_name = newer.display_name.or(self.display_name.take());
    }
}

fn matches(pattern: &str, value: &str) -> bool {
    Regex::new(&format!("^(?i:{pattern})$"))
        .expect("the reviewer patterns are valid")
        .is_match(value)
}

pub fn merge(
    current: Vec<Reviewer>,
    requested: Vec<Reviewer>,
    author: Option<&Reviewer>,
) -> Vec<Reviewer> {
    let mut merged: Vec<Reviewer> = Vec::new();
    for reviewer in current.into_iter().chain(requested) {
        if author.is_some_and(|author| author.is_same_person(&reviewer)) {
            continue;
        }
        match merged
            .iter_mut()
            .find(|known| known.is_same_person(&reviewer))
        {
            Some(known) => known.absorb(reviewer),
            None => merged.push(reviewer),
        }
    }
    merged
}

pub fn added(existing: &[Reviewer], merged: &[Reviewer]) -> Vec<Reviewer> {
    merged
        .iter()
        .filter(|reviewer| !existing.iter().any(|known| known.is_same_person(reviewer)))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "a1b2c3d4-e5f6-7890-abcd-ef1234567890";

    fn reviewer(uuid: &str, account_id: &str, name: &str) -> Reviewer {
        let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        Reviewer {
            uuid: some(uuid),
            account_id: some(account_id),
            display_name: some(name),
        }
    }

    #[test]
    fn parse_normalizes_uuids() {
        let expected = reviewer(&format!("{{{ID}}}"), "", "");
        assert_eq!(Reviewer::parse(ID).unwrap(), expected);
        assert_eq!(
            Reviewer::parse(&format!(" {{{}}} ", ID.to_uppercase())).unwrap(),
            expected
        );
    }

    #[test]
    fn parse_keeps_account_ids() {
        for id in [
            "5b10ac8d82e05b22cc7d4ef5".to_owned(),
            format!("557058:{ID}"),
        ] {
            assert_eq!(Reviewer::parse(&id).unwrap(), reviewer("", &id, ""));
        }
    }

    #[test]
    fn parse_rejects_other_text() {
        assert_eq!(
            Reviewer::parse(" ").unwrap_err(),
            "Reviewer ID cannot be empty."
        );
        for text in ["lan", &format!("{{{ID}"), &format!("{ID}0"), "557058:"] {
            assert!(
                Reviewer::parse(text)
                    .unwrap_err()
                    .starts_with("Invalid reviewer ID")
            );
        }
    }

    #[test]
    fn merge_drops_the_author_and_combines_duplicates() {
        let merged = merge(
            vec![reviewer("{a}", "1", "")],
            vec![
                reviewer("{me}", "", "Me"),
                reviewer("", "1", "An"),
                reviewer("{b}", "", ""),
            ],
            Some(&reviewer("{me}", "", "")),
        );
        assert_eq!(
            merged,
            [reviewer("{a}", "1", "An"), reviewer("{b}", "", "")]
        );
    }

    #[test]
    fn people_without_ids_are_never_the_same() {
        assert!(!reviewer("", "", "An").is_same_person(&reviewer("", "", "An")));
    }

    #[test]
    fn added_lists_only_new_people() {
        let old = reviewer("{a}", "", "");
        let new = reviewer("{b}", "", "");
        assert_eq!(
            added(std::slice::from_ref(&old), &[old.clone(), new.clone()]),
            [new]
        );
    }

    #[test]
    fn label_prefers_the_name() {
        assert_eq!(reviewer("{a}", "1", "An").label(), "An");
        assert_eq!(reviewer("{a}", "1", "").label(), "{a}");
        assert_eq!(reviewer("", "1", "").label(), "1");
        assert_eq!(Reviewer::default().label(), "(unknown)");
    }
}
