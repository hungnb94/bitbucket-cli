use super::{confirmed, reviewers};
use crate::cli::CreateArgs;
use crate::core::create::{BranchFlags, Branches, choose_branches};
use crate::core::reviewers::Reviewer;
use crate::shell::api::{NewPullRequest, PullRequests};
use crate::shell::git;
use crate::shell::output::{Exit, fail, print, refuse, succeed, with_spinner};

pub fn run(api: &PullRequests, args: &CreateArgs) -> Result<(), Exit> {
    let flags = BranchFlags {
        source: args.source.as_deref(),
        target: args.target.as_deref(),
    };
    let branches = choose_branches(flags, git::current_branch, git::default_target)
        .map_err(|message| refuse(&message))?;
    let reviewers = if args.reviewers.is_empty() {
        Vec::new()
    } else {
        with_spinner("Resolving reviewers...", || {
            reviewers::resolve(api, &args.reviewers, Vec::new(), None)
        })
        .map_err(|message| fail(&message))?
    };
    if !args.yes {
        print(&summary(args, &branches, &reviewers));
        if !confirmed("Create PR?")? {
            return Ok(());
        }
    }
    let new = NewPullRequest {
        title: &args.title,
        source: &branches.source,
        target: &branches.target,
        description: args.description.as_deref(),
        reviewers: &reviewers,
    };
    let saved = with_spinner("Creating pull request...", || api.create(&new))
        .map_err(|message| fail(&message))?;
    succeed(&format!("PR #{} created: {}", saved.id, saved.url));
    Ok(())
}

fn summary(args: &CreateArgs, branches: &Branches, reviewers: &[Reviewer]) -> String {
    let names: Vec<&str> = reviewers.iter().map(Reviewer::label).collect();
    let names = if names.is_empty() {
        "(none)".into()
    } else {
        names.join(", ")
    };
    format!(
        "\n  Title:   {}\n  Source:  {} → {}\n  Desc:    {}\n  Reviewers: {names}\n",
        args.title,
        branches.source,
        branches.target,
        args.description.as_deref().unwrap_or("(none)"),
    )
}
