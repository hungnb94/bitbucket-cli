use super::{confirmed, reviewers};
use crate::cli::UpdateArgs;
use crate::core::pull_request::{PullRequest, User};
use crate::core::reviewers::{Reviewer, added};
use crate::core::update::{Changes, or_none};
use crate::shell::api::PullRequests;
use crate::shell::output::{Exit, fail, print, refuse, stdout_style, succeed, with_spinner};

pub fn run(api: &PullRequests, id: i64, args: &UpdateArgs) -> Result<(), Exit> {
    if args
        .title
        .as_deref()
        .is_some_and(|title| title.trim().is_empty())
    {
        return Err(refuse("--title cannot be empty."));
    }
    let current = with_spinner("Fetching pull request...", || api.get(id))
        .map_err(|message| fail(&message))?;
    if args.title.is_none() && args.description.is_none() && args.reviewers.is_empty() {
        print_current(&current);
        return Ok(());
    }

    let mut changes =
        Changes::between(&current, args.title.as_deref(), args.description.as_deref());
    let mut new_reviewers = Vec::new();
    if !args.reviewers.is_empty() {
        let merged = merged_reviewers(api, &current, args).map_err(|message| fail(&message))?;
        new_reviewers = added(&existing_reviewers(&current), &merged);
        changes.reviewers = (!new_reviewers.is_empty()).then_some(merged);
    }
    if changes.is_empty() {
        print("Nothing to update.");
        return Ok(());
    }
    if !args.yes {
        print(&changes.summary(&current, &new_reviewers, stdout_style()));
        if !confirmed(&format!("Update PR #{id}?"))? {
            return Ok(());
        }
    }
    let url = with_spinner("Updating pull request...", || {
        api.update(id, &current, &changes)
    })
    .map_err(|message| fail(&message))?;
    succeed(&format!("PR #{id} updated: {url}"));
    Ok(())
}

fn merged_reviewers(
    api: &PullRequests,
    current: &PullRequest,
    args: &UpdateArgs,
) -> Result<Vec<Reviewer>, String> {
    let author = Some(current.author.clone().into_reviewer())
        .filter(|author| author.uuid.is_some() || author.account_id.is_some());
    reviewers::resolve(api, &args.reviewers, existing_reviewers(current), author)
}

fn existing_reviewers(pr: &PullRequest) -> Vec<Reviewer> {
    pr.reviewers
        .iter()
        .cloned()
        .map(User::into_reviewer)
        .collect()
}

fn print_current(pr: &PullRequest) {
    let hints = [
        "Run with flags to update, e.g.:",
        "  --title \"New title\"",
        "  --description \"New description\"",
        "  --default-reviewers",
    ]
    .map(|hint| stdout_style().dim(hint));
    print(&format!(
        "\n  Title:       {}\n  Description: {}\n\n{}",
        pr.title,
        or_none(&pr.description),
        hints.join("\n"),
    ));
}
