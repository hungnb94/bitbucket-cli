use super::parse_positive;
use crate::cli::{ListArgs, StateFilter};
use crate::core::format;
use crate::shell::api::PullRequests;
use crate::shell::output::{Exit, fail, print, stdout_style, with_spinner};
use jiff::Timestamp;

pub fn list(api: &PullRequests, args: &ListArgs) -> Result<(), Exit> {
    let limit = parse_positive(&args.limit, "--limit must be a positive integer")?;
    let state = match args.state {
        StateFilter::Open => Some("OPEN"),
        StateFilter::Merged => Some("MERGED"),
        StateFilter::Declined => Some("DECLINED"),
        StateFilter::All => None,
    };
    let prs = with_spinner("Fetching pull requests...", || api.list(state, limit))
        .map_err(|message| fail(&message))?;
    print(&format::list(&prs, Timestamp::now(), stdout_style()));
    Ok(())
}

pub fn view(api: &PullRequests, id: i64) -> Result<(), Exit> {
    let (pr, stat) = with_spinner("Fetching pull request...", || {
        std::thread::scope(|scope| {
            let stat = scope.spawn(|| api.diff_stat(id));
            let pr = api.get(id)?;
            let stat = stat.join().expect("the diffstat request does not panic")?;
            Ok((pr, stat))
        })
    })
    .map_err(|message: String| fail(&message))?;
    print(&format::view(&pr, stat, stdout_style()));
    Ok(())
}

pub fn diff(api: &PullRequests, id: i64) -> Result<(), Exit> {
    let diff =
        with_spinner("Fetching diff...", || api.diff(id)).map_err(|message| fail(&message))?;
    print(&format::diff(&diff, stdout_style()));
    Ok(())
}
