use crate::cli::ReviewerArgs;
use crate::core::reviewers::{Reviewer, merge};
use crate::shell::api::{PullRequests, UserError};

pub fn resolve(
    api: &PullRequests,
    args: &ReviewerArgs,
    current: Vec<Reviewer>,
    author: Option<Reviewer>,
) -> Result<Vec<Reviewer>, String> {
    let explicit = args
        .reviewer
        .iter()
        .map(|id| Reviewer::parse(id))
        .collect::<Result<Vec<_>, _>>()?;
    let mut requested = Vec::new();
    if args.default_reviewers {
        requested = api.default_reviewers()?;
    }
    requested.extend(explicit);
    let author = match author {
        Some(author) => Some(author),
        None => find_author(api, args.default_reviewers)?,
    };
    Ok(merge(current, requested, author.as_ref()))
}

/// Reading `/user` needs an extra token scope. With only explicit reviewers the caller
/// chose every ID, so a token without that scope does not block the pull request.
fn find_author(api: &PullRequests, is_required: bool) -> Result<Option<Reviewer>, String> {
    match api.current_user() {
        Ok(user) => Ok(Some(user)),
        Err(UserError::Forbidden(_)) if !is_required => Ok(None),
        Err(error) => Err(error.into_message()),
    }
}
