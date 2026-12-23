use crate::core::create;
use crate::core::remote_url::{self, Repository};
use std::process::Command;

pub fn repository() -> Result<Repository, String> {
    let url = git(&["remote", "get-url", "origin"])
        .ok_or("Could not detect workspace/repo from git remote origin.")?;
    remote_url::parse(url.trim())
        .ok_or_else(|| "Remote origin is not a Bitbucket repository.".into())
}

pub fn current_branch() -> Result<String, String> {
    git(&["branch", "--show-current"])
        .map(|branch| branch.trim().to_owned())
        .filter(|branch| !branch.is_empty())
        .ok_or_else(|| "Could not detect current branch. Are you in a git repo?".into())
}

pub fn default_target() -> Result<String, String> {
    git(&["branch", "-a", "--no-color"])
        .and_then(|branches| create::default_target(&branches))
        .map(str::to_owned)
        .ok_or_else(|| "Could not detect default target branch. Use --target <branch>.".into())
}

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}
