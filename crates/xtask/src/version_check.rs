//! Checks the version bump of a pull request against the latest release.

use crate::bump::{
    BUMPS, Bump, Suggestion, Version, next, parse_labels, parse_version, show, suggest,
};
use crate::{manifest, output_of};

const HOW_TO_BUMP: &str = "
Set `version` under `[workspace.package]` in `Cargo.toml` on your branch, then update the lockfile and commit both:

```bash
cargo check
git add Cargo.toml Cargo.lock
```";

struct Verdict {
    releases: bool,
    errors: Vec<String>,
    warnings: Vec<String>,
}

pub fn run(pr_manifest: Option<&str>, report_file: Option<&str>) -> Result<bool, String> {
    let (report, passed) = match check(pr_manifest.unwrap_or("Cargo.toml")) {
        Ok(result) => result,
        Err(message) => (
            format!("### Version check: Failed\n\n- :x: {message}\n"),
            false,
        ),
    };
    println!("{report}");
    if let Some(path) = report_file {
        std::fs::write(path, &report)
            .map_err(|error| format!("Could not write {path}: {error}"))?;
    }
    Ok(passed)
}

fn check(pr_manifest: &str) -> Result<(String, bool), String> {
    let variable = |name| std::env::var(name).unwrap_or_default();
    let tags = output_of("git", &["tag", "-l"])?;
    let base = latest(tags.lines(), &manifest::read_version("Cargo.toml")?)?;
    let version = manifest::read_version(pr_manifest)?;
    let suggestion = suggest(
        &variable("PR_TITLE"),
        &variable("PR_BODY"),
        &parse_labels(&variable("PR_LABELS")),
    )?;
    let verdict = judge(base, &version, &suggestion);
    let passed = verdict.errors.is_empty();
    Ok((report(base, &version, &suggestion, &verdict), passed))
}

/// The base branch can be ahead of the tags while a release is pending or failed. Without
/// its version, a second pull request with the same bump would pass.
fn latest<'a>(
    tags: impl Iterator<Item = &'a str>,
    base_branch_version: &str,
) -> Result<Version, String> {
    tags.map(|tag| tag.trim().trim_start_matches('v'))
        .chain([base_branch_version])
        .filter_map(parse_version)
        .max()
        .ok_or_else(|| "No release tag and no valid version on the base branch.".into())
}

fn judge(base: Version, text: &str, suggestion: &Suggestion) -> Verdict {
    let mut verdict = Verdict {
        releases: false,
        errors: Vec::new(),
        warnings: Vec::new(),
    };
    let latest = show(base);
    let reason = &suggestion.reason;
    let Some(version) = parse_version(text) else {
        let error = format!("Version '{text}' is not valid SemVer (expected X.Y.Z).");
        verdict.errors.push(error);
        return verdict;
    };
    if version == base {
        if let Some(bump) = suggestion.bump {
            verdict.errors.push(format!(
                "Version was not bumped from {latest}, but this PR needs a {bump} release ({reason}). Bump the version, or add the 'skip-release' label."
            ));
        }
        return verdict;
    }
    if version < base {
        verdict.errors.push(format!(
            "Version {text} is lower than the latest release {latest}."
        ));
        return verdict;
    }
    let Some(actual) = BUMPS.into_iter().find(|bump| next(base, *bump) == version) else {
        let valid = BUMPS.map(|bump| show(next(base, bump))).join(", ");
        verdict.errors.push(format!(
            "Version {text} is not a single step from {latest}. Valid next versions: {valid}."
        ));
        return verdict;
    };
    match suggestion.bump {
        Some(Bump::Major) if actual != Bump::Major => {
            let major = show(next(base, Bump::Major));
            verdict.errors.push(format!(
                "This PR is a breaking change ({reason}) but the bump is {actual}. Bump major to {major}."
            ));
        }
        Some(suggested) if suggested != actual => verdict.warnings.push(format!(
            "Bump is {actual} but the PR title suggests {suggested} ({reason}). Keep it if the scope really is {actual}."
        )),
        _ => {}
    }
    verdict.releases = verdict.errors.is_empty();
    verdict
}

fn report(base: Version, version: &str, suggestion: &Suggestion, verdict: &Verdict) -> String {
    let passed = verdict.errors.is_empty();
    let reason = &suggestion.reason;
    let mut lines = vec![
        format!(
            "### Version check: {}\n",
            if passed { "Passed" } else { "Failed" }
        ),
        format!("- Latest release: `{}`", show(base)),
        format!("- Version in this PR: `{version}`"),
        match suggestion.bump {
            None => format!("- Suggested bump: none ({reason})"),
            Some(bump) => {
                let target = show(next(base, bump));
                format!("- Suggested bump: **{bump}** to `{target}` ({reason})")
            }
        },
    ];
    if verdict.releases {
        lines.push(format!(
            "- On merge: publish `{version}` to GitHub Releases"
        ));
    } else if passed {
        lines.push("- On merge: no release".into());
    }
    lines.extend(verdict.errors.iter().map(|error| format!("- :x: {error}")));
    lines.extend(
        verdict
            .warnings
            .iter()
            .map(|warning| format!("- :warning: {warning}")),
    );
    lines.push(HOW_TO_BUMP.into());
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: Version = (1, 2, 0);

    fn wants(bump: Option<Bump>) -> Suggestion {
        Suggestion {
            bump,
            reason: "why".into(),
        }
    }

    #[test]
    fn a_matching_bump_releases() {
        let verdict = judge(BASE, "1.3.0", &wants(Some(Bump::Minor)));
        assert!(verdict.errors.is_empty() && verdict.warnings.is_empty() && verdict.releases);
    }

    #[test]
    fn an_unchanged_version_passes_only_without_a_release() {
        let verdict = judge(BASE, "1.2.0", &wants(Some(Bump::Minor)));
        assert!(verdict.errors[0].contains("not bumped"));
        let verdict = judge(BASE, "1.2.0", &wants(None));
        assert!(verdict.errors.is_empty() && !verdict.releases);
    }

    #[test]
    fn skipping_ahead_going_back_or_nonsense_fails() {
        for version in ["1.4.0", "1.1.9", "2.1.0", "2.0.0-beta"] {
            let verdict = judge(BASE, version, &wants(Some(Bump::Minor)));
            assert_eq!(verdict.errors.len(), 1, "{version}");
            assert!(!verdict.releases);
        }
    }

    #[test]
    fn a_breaking_change_needs_a_major_bump() {
        let breaking = wants(Some(Bump::Major));
        assert_eq!(judge(BASE, "1.3.0", &breaking).errors.len(), 1);
        assert!(judge(BASE, "2.0.0", &breaking).errors.is_empty());
    }

    #[test]
    fn a_different_bump_only_warns() {
        let verdict = judge(BASE, "1.2.1", &wants(Some(Bump::Minor)));
        assert!(verdict.releases);
        assert_eq!(verdict.warnings.len(), 1);
    }

    #[test]
    fn latest_compares_numbers_and_includes_the_base_branch() {
        let tags = ["1.0.2", "v1.1.0", "foo", "1.0.10"];
        assert_eq!(latest(tags.into_iter(), "1.0.0").unwrap(), (1, 1, 0));
        assert_eq!(latest(tags.into_iter(), "1.2.0").unwrap(), (1, 2, 0));
        assert!(latest([].into_iter(), "x").is_err());
    }

    #[test]
    fn report_names_the_result_and_the_next_step() {
        let suggestion = wants(Some(Bump::Major));
        let verdict = judge(BASE, "2.0.0", &suggestion);
        let text = report(BASE, "2.0.0", &suggestion, &verdict);
        assert!(text.starts_with("### Version check: Passed\n\n- Latest release: `1.2.0`\n"));
        assert!(text.contains("publish `2.0.0` to GitHub Releases"));
        assert!(text.contains("cargo check"));
    }
}
