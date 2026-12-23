use regex_lite::Regex;

pub fn read_version(path: &str) -> Result<String, String> {
    let toml =
        std::fs::read_to_string(path).map_err(|error| format!("Could not read {path}: {error}"))?;
    workspace_version(&toml)
        .ok_or_else(|| format!("{path} has no version under [workspace.package]."))
}

fn workspace_version(toml: &str) -> Option<String> {
    let (_, section) = toml.split_once("[workspace.package]")?;
    let section = section.split("\n[").next()?;
    Regex::new(r#"(?m)^version\s*=\s*"([^"]*)""#)
        .expect("the version pattern is valid")
        .captures(section)
        .map(|captures| captures[1].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_workspace_version_only() {
        let toml = "[package]\nversion = \"0.0.0\"\n\n[workspace.package]\nedition = \"2024\"\nversion = \"2.0.0\"\n\n[workspace.dependencies]\nversion = \"9.9.9\"\n";
        assert_eq!(workspace_version(toml).as_deref(), Some("2.0.0"));
        assert_eq!(
            workspace_version("[workspace.package]\nversion = \"2.1.0\"").as_deref(),
            Some("2.1.0")
        );
    }

    #[test]
    fn does_not_borrow_a_version_from_the_next_section() {
        let toml = "[workspace.package]\nedition = \"2024\"\n[package]\nversion = \"1.0.0\"\n";
        assert_eq!(workspace_version(toml), None);
        assert_eq!(workspace_version("[workspace]\nmembers = []\n"), None);
    }
}
