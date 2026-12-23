//! Fails when changes that need a release reached main without a version bump.
//!
//! Two pull requests that bump to the same version merge cleanly, because git sees the same
//! edit twice. The second one is then never released: its version already exists.

use crate::bump::{Bump, next, parse_version, show, suggest};
use crate::{manifest, output_of};

#[derive(Clone, Debug, Default)]
struct Commit {
    sha: String,
    subject: String,
    body: String,
    labels: Vec<String>,
}

impl Commit {
    fn bump(&self) -> Option<Bump> {
        suggest(&self.subject, &self.body, &self.labels).ok()?.bump
    }

    fn short_sha(&self) -> &str {
        &self.sha[..self.sha.len().min(7)]
    }
}

pub fn run(since: &str, until: &str) -> Result<bool, String> {
    let version = manifest::read_version("Cargo.toml")?;
    let range = format!("{since}..{until}");
    let log = output_of("git", &["log", "--format=%H%x09%s%x09%b%x00", &range])?;
    let mut unreleased = Vec::new();
    for mut commit in parse_log(&log).into_iter().filter(|c| c.bump().is_some()) {
        commit.labels = pull_request_labels(&commit)?;
        if commit.bump().is_some() {
            unreleased.push(commit);
        }
    }
    if unreleased.is_empty() {
        println!("No unreleased changes after {version}.");
        return Ok(true);
    }
    eprintln!("{}", explain(&version, &unreleased)?);
    Ok(false)
}

fn parse_log(log: &str) -> Vec<Commit> {
    log.split('\0')
        .map(|record| record.trim_start_matches('\n'))
        .filter(|record| !record.is_empty())
        .map(|record| {
            let mut fields = record.splitn(3, '\t').map(str::to_owned);
            let mut field = || fields.next().unwrap_or_default();
            Commit {
                sha: field(),
                subject: field(),
                body: field(),
                labels: Vec::new(),
            }
        })
        .collect()
}

fn pull_request_labels(commit: &Commit) -> Result<Vec<String>, String> {
    let Ok(repository) = std::env::var("GITHUB_REPOSITORY") else {
        return Ok(Vec::new());
    };
    let path = format!("repos/{repository}/commits/{}/pulls", commit.sha);
    output_of("gh", &["api", &path, "--jq", ".[].labels[].name"])
        .map(|names| names.lines().map(str::to_owned).collect())
        .map_err(|error| {
            format!(
                "Could not read the PR labels of {}: {error}",
                commit.short_sha()
            )
        })
}

fn explain(version: &str, commits: &[Commit]) -> Result<String, String> {
    let current = parse_version(version).ok_or("Cargo.toml has an invalid version.")?;
    let bump = commits
        .iter()
        .filter_map(Commit::bump)
        .max()
        .unwrap_or(Bump::Patch);
    let list: Vec<String> = commits
        .iter()
        .map(|commit| format!("- {} {}", commit.short_sha(), commit.subject))
        .collect();
    Ok(format!(
        "These commits reached main after {version} was set, so they are not released:\n{}\n\nOpen a PR that sets the version in Cargo.toml to {} ({bump}), then run `cargo check` to update Cargo.lock.",
        list.join("\n"),
        show(next(current, bump)),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(subject: &str) -> Commit {
        Commit {
            sha: "abcdef1234567".into(),
            subject: subject.into(),
            ..Commit::default()
        }
    }

    #[test]
    fn only_releasing_commits_have_a_bump() {
        assert_eq!(
            commit("feat(pr): add reviewers (#18)").bump(),
            Some(Bump::Minor)
        );
        assert_eq!(commit("docs: update README (#19)").bump(), None);
        assert_eq!(commit("Merge pull request #5 from x/y").bump(), None);
        let mut skipped = commit("feat: x");
        skipped.labels = vec!["skip-release".into()];
        assert_eq!(skipped.bump(), None);
    }

    #[test]
    fn log_records_keep_tabs_and_lines_in_the_body() {
        let log =
            "a1\tfix: drop flag\t* one\ttwo\n\nBREAKING CHANGE: removed --x\n\0\nb2\tci: y\t\0\n";
        let commits = parse_log(log);
        assert_eq!(commits.len(), 2);
        assert!(commits[0].body.contains("one\ttwo"));
        assert_eq!(commits[0].bump(), Some(Bump::Major));
        assert_eq!(commits[1].sha, "b2");
    }

    #[test]
    fn explain_asks_for_the_largest_bump() {
        let text = explain("1.3.0", &[commit("fix: a"), commit("feat: b")]).unwrap();
        assert!(text.contains("- abcdef1 feat: b"));
        assert!(text.contains("to 1.4.0 (minor)"));
        let text = explain("1.3.0", &[commit("feat!: drop flag")]).unwrap();
        assert!(text.contains("to 2.0.0 (major)"));
    }
}
