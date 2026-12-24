use super::js_compat::{length, pad_end, take};
use super::pull_request::{DiffStat, Participant, PullRequest};
use super::style::Style;
use super::update::or_none;
use jiff::Timestamp;

const STATE_WIDTH: usize = 10;
const UPDATED_WIDTH: usize = 10;
const MAX_TITLE_WIDTH: usize = 40;
const MAX_RULE_WIDTH: usize = 60;

pub fn list(prs: &[PullRequest], now: Timestamp, style: Style) -> String {
    if prs.is_empty() {
        return "  No pull requests found.".into();
    }
    let widest = |min: usize, text: fn(&PullRequest) -> String| {
        prs.iter().map(|pr| length(&text(pr))).fold(min, usize::max)
    };
    let id_width = widest(4, |pr| pr.id.to_string());
    let title_width = widest(5, |pr| pr.title.clone()).min(MAX_TITLE_WIDTH);
    let author_width = widest(6, |pr| pr.author.display_name.clone());

    let header = [
        pad_end("ID", id_width),
        pad_end("Title", title_width),
        pad_end("Author", author_width),
        pad_end("Status", STATE_WIDTH),
        "Updated".into(),
    ];
    let rule = [
        id_width,
        title_width,
        author_width,
        STATE_WIDTH,
        UPDATED_WIDTH,
    ]
    .map(|width| "─".repeat(width));
    let rows = prs.iter().map(|pr| {
        [
            pad_end(&pr.id.to_string(), id_width),
            fit_title(&pr.title, title_width),
            pad_end(&pr.author.display_name, author_width),
            state(&pr.state, style),
            time_ago(&pr.updated_on, now),
        ]
    });
    [header, rule]
        .into_iter()
        .chain(rows)
        .map(|cells| format!("  {}", cells.join("  ")))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn view(pr: &PullRequest, stat: DiffStat, style: Style) -> String {
    let names: Vec<&str> = pr
        .reviewers
        .iter()
        .map(|r| r.display_name.as_str())
        .collect();
    let reviewers = if names.is_empty() {
        "(none)".into()
    } else {
        names.join(", ")
    };
    let plural = if stat.files_changed == 1 { "" } else { "s" };
    let mut lines = vec![
        String::new(),
        format!("  #{}  {}", pr.id, pr.title),
        format!(
            "  {}",
            "─".repeat(MAX_RULE_WIDTH.min(length(&pr.title) + 8))
        ),
        format!("  Author:     {}", pr.author.display_name),
        format!("  Reviewers:  {reviewers}"),
        format!("  Approved:   {}", approvals(pr.participants.as_deref())),
        format!("  Status:     {}", state(&pr.state, style)),
        format!(
            "  Branch:     {} → {}",
            pr.source.branch.name, pr.destination.branch.name
        ),
        format!(
            "  Changes:    +{} -{}  ·  {} file{plural}",
            stat.additions, stat.deletions, stat.files_changed
        ),
        String::new(),
    ];
    if !pr.description.trim().is_empty() {
        lines.push("  Description:".into());
        lines.extend(pr.description.split('\n').map(|line| format!("  {line}")));
        lines.push(String::new());
    }
    lines.join("\n")
}

fn approvals(participants: Option<&[Participant]>) -> String {
    let Some(participants) = participants else {
        return "(unknown)".into();
    };
    let names: Vec<&str> = participants
        .iter()
        .filter(|participant| participant.approved)
        .map(|participant| participant.user.display_name.as_str())
        .collect();
    or_none(&names.join(", ")).to_owned()
}

pub fn diff(text: &str, style: Style) -> String {
    text.split('\n')
        .map(|line| {
            if line.starts_with("+++") || line.starts_with("---") {
                line.to_owned()
            } else if line.starts_with('+') {
                style.green(line)
            } else if line.starts_with('-') {
                style.red(line)
            } else if line.starts_with("@@") {
                style.cyan(line)
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn fit_title(title: &str, width: usize) -> String {
    if length(title) > width {
        format!("{}…", take(title, width - 1))
    } else {
        pad_end(title, width)
    }
}

fn state(state: &str, style: Style) -> String {
    let padded = pad_end(state, STATE_WIDTH);
    match state {
        "OPEN" => style.green(&padded),
        "MERGED" => style.blue(&padded),
        "DECLINED" => style.red(&padded),
        _ => padded,
    }
}

fn time_ago(updated_on: &str, now: Timestamp) -> String {
    let Ok(updated) = updated_on.parse::<Timestamp>() else {
        return "unknown".into();
    };
    let seconds = (now.as_millisecond() - updated.as_millisecond()).div_euclid(1000);
    match seconds {
        ..60 => format!("{seconds}s ago"),
        60..3600 => format!("{}m ago", seconds / 60),
        3600..86400 => format!("{}h ago", seconds / 3600),
        _ => format!("{}d ago", seconds / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::pull_request::sample;

    const PLAIN: Style = Style { colored: false };
    const COLORED: Style = Style { colored: true };

    #[test]
    fn time_ago_rounds_down_at_each_unit() {
        let now: Timestamp = "2024-03-10T00:00:00Z".parse().unwrap();
        for (updated, text) in [
            ("2024-03-09T23:59:00.500+00:00", "59s ago"),
            ("2024-03-09T23:59:00+00:00", "1m ago"),
            ("2024-03-09T23:00:01+00:00", "59m ago"),
            ("2024-03-09T23:00:00+00:00", "1h ago"),
            ("2024-03-09T00:00:01+00:00", "23h ago"),
            ("2024-03-09T07:00:00+07:00", "1d ago"),
            ("2024-01-10T00:00:00+00:00", "60d ago"),
            ("2024-03-10T00:00:02+00:00", "-2s ago"),
            ("not a date", "unknown"),
        ] {
            assert_eq!(time_ago(updated, now), text, "{updated}");
        }
    }

    #[test]
    fn title_exactly_at_the_limit_is_not_cut() {
        assert_eq!(fit_title(&"x".repeat(40), 40), "x".repeat(40));
        assert_eq!(
            fit_title(&"x".repeat(41), 40),
            format!("{}…", "x".repeat(39))
        );
    }

    #[test]
    fn states_are_padded_inside_the_color() {
        assert_eq!(state("OPEN", COLORED), "\x1b[32mOPEN      \x1b[39m");
        assert_eq!(state("SUPERSEDED", COLORED), "SUPERSEDED");
    }

    #[test]
    fn diff_colors_changes_but_not_file_headers() {
        assert_eq!(
            diff("--- a\n+++ b\n@@ -1 @@\n-x\n+y\n z\n", COLORED),
            "--- a\n+++ b\n\x1b[36m@@ -1 @@\x1b[39m\n\x1b[31m-x\x1b[39m\n\x1b[32m+y\x1b[39m\n z\n"
        );
    }

    #[test]
    fn empty_list_says_so() {
        assert_eq!(
            list(&[], Timestamp::UNIX_EPOCH, PLAIN),
            "  No pull requests found."
        );
    }

    #[test]
    fn view_skips_a_blank_description() {
        let mut pr = sample("T");
        pr.description = " \n".into();
        assert!(!view(&pr, DiffStat::default(), PLAIN).contains("Description:"));
    }

    #[test]
    fn approvals_tell_nobody_apart_from_unknown() {
        let participants = |json| serde_json::from_value::<Vec<Participant>>(json).unwrap();
        let some = participants(serde_json::json!([
            {"user": {"display_name": "Minh"}, "approved": true},
            {"user": {"display_name": "Lan"}, "approved": false},
            {"user": {"display_name": "An"}, "approved": true},
        ]));
        assert_eq!(approvals(Some(&some)), "Minh, An");
        assert_eq!(approvals(Some(&some[1..2])), "(none)");
        assert_eq!(approvals(Some(&[])), "(none)");
        assert_eq!(approvals(None), "(unknown)");
    }
}
