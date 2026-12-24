use super::{confirmed, parse_positive};
use crate::cli::CommentArgs;
use crate::shell::api::{InlinePosition, PullRequests};
use crate::shell::output::{Exit, fail, refuse, succeed, with_spinner};

pub fn approve(api: &PullRequests, id: i64, yes: bool) -> Result<(), Exit> {
    if !yes && !confirmed_for(api, id, "Approve")? {
        return Ok(());
    }
    with_spinner("Approving...", || api.approve(id)).map_err(|message| fail(&message))?;
    succeed(&format!("PR #{id} approved"));
    Ok(())
}

pub fn decline(api: &PullRequests, id: i64, yes: bool) -> Result<(), Exit> {
    if !yes && !confirmed_for(api, id, "Decline")? {
        return Ok(());
    }
    with_spinner("Declining...", || api.decline(id)).map_err(|message| fail(&message))?;
    succeed(&format!("PR #{id} declined"));
    Ok(())
}

fn confirmed_for(api: &PullRequests, id: i64, verb: &str) -> Result<bool, Exit> {
    let pr = with_spinner("Fetching pull request...", || api.get(id))
        .map_err(|message| fail(&message))?;
    confirmed(&format!("{verb} PR #{id} \"{}\"?", pr.title))
}

pub fn check_inline_flags(args: &CommentArgs) -> Result<(), Exit> {
    if inline_flag(&args.file).is_some() == inline_flag(&args.line).is_some() {
        Ok(())
    } else {
        Err(refuse("--file and --line must be used together."))
    }
}

fn inline_flag(flag: &Option<String>) -> Option<&str> {
    flag.as_deref().filter(|value| !value.is_empty())
}

pub fn comment(api: &PullRequests, id: i64, args: &CommentArgs) -> Result<(), Exit> {
    let inline = match (inline_flag(&args.file), inline_flag(&args.line)) {
        (Some(path), Some(line)) => {
            let line = parse_positive(line, "--line must be a positive integer.")?;
            Some(InlinePosition { path, line })
        }
        _ => None,
    };
    with_spinner("Posting comment...", || {
        api.comment(id, &args.message, inline.as_ref())
    })
    .map_err(|message| fail(&message))?;
    succeed(&match inline {
        Some(at) => format!("Inline comment posted on {}:{}", at.path, at.line),
        None => format!("Comment posted on PR #{id}"),
    });
    Ok(())
}
