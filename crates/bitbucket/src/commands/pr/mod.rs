mod create;
mod react;
mod read;
mod reviewers;
mod update;

use super::auth::require_login;
use crate::cli::{PrArgs, PrCommand, RepositoryArgs};
use crate::core::js_compat::parse_int;
use crate::core::remote_url::Repository;
use crate::shell::api::PullRequests;
use crate::shell::git;
use crate::shell::output::{Exit, print, refuse, stdout_style};
use crate::shell::prompt;

pub fn run(args: PrArgs) -> Result<(), Exit> {
    let credentials = require_login()?;
    if let PrCommand::Comment(comment) = &args.command {
        react::check_inline_flags(comment)?;
    }
    let repository = find_repository(&args.repository)?;
    let api = PullRequests::new(&credentials, &repository);
    match args.command {
        PrCommand::List(args) => read::list(&api, &args),
        PrCommand::View(args) => read::view(&api, parse_id(&args.id)?),
        PrCommand::Diff(args) => read::diff(&api, parse_id(&args.id)?),
        PrCommand::Approve(args) => react::approve(&api, parse_id(&args.pr.id)?, args.yes),
        PrCommand::Decline(args) => react::decline(&api, parse_id(&args.pr.id)?, args.yes),
        PrCommand::Comment(args) => react::comment(&api, parse_id(&args.pr.id)?, &args),
        PrCommand::Create(args) => create::run(&api, &args),
        PrCommand::Update(args) => update::run(&api, parse_id(&args.pr.id)?, &args),
    }
}

fn find_repository(flags: &RepositoryArgs) -> Result<Repository, Exit> {
    let workspace = non_empty("--workspace", flags.workspace.as_deref())?;
    let repo = non_empty("--repo", flags.repo.as_deref())?;
    if let (Some(workspace), Some(repo)) = (&workspace, &repo) {
        return Ok(Repository {
            workspace: workspace.clone(),
            repo: repo.clone(),
        });
    }
    let inferred = git::repository().map_err(|message| refuse(&message))?;
    Ok(Repository {
        workspace: workspace.unwrap_or(inferred.workspace),
        repo: repo.unwrap_or(inferred.repo),
    })
}

fn non_empty(name: &str, flag: Option<&str>) -> Result<Option<String>, Exit> {
    match flag.map(str::trim) {
        Some("") => Err(refuse(&format!("{name} cannot be empty."))),
        value => Ok(value.map(str::to_owned)),
    }
}

fn parse_id(raw: &str) -> Result<i64, Exit> {
    parse_int(raw).ok_or_else(|| refuse(&format!("Invalid PR ID: {raw}")))
}

fn parse_positive(raw: &str, complaint: &str) -> Result<i64, Exit> {
    parse_int(raw)
        .filter(|number| *number >= 1)
        .ok_or_else(|| refuse(complaint))
}

/// Leaving the prompt with Ctrl+C or a closed stdin is a quiet, successful stop.
fn confirmed(question: &str) -> Result<bool, Exit> {
    let answer = prompt::confirm(question).map_err(|_| Exit(0))?;
    if !answer {
        print(&stdout_style().dim("Cancelled."));
    }
    Ok(answer)
}
