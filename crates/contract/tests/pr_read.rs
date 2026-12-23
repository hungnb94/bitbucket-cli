use contract::{Reply, Sandbox};
use serde_json::{Value, json};
use std::time::{Duration, SystemTime};

const LIST: &str = "GET /repositories/acme/shop/pullrequests";
const PR: &str = "GET /repositories/acme/shop/pullrequests/42";
const DIFF: &str = "GET /repositories/acme/shop/pullrequests/42/diff";
const DIFFSTAT: &str = "GET /repositories/acme/shop/pullrequests/42/diffstat";

fn page(values: Value) -> Reply {
    Reply::Json(200, json!({ "values": values }))
}

fn updated_ago(seconds: u64) -> String {
    let instant = SystemTime::now() - Duration::from_secs(seconds);
    humantime::format_rfc3339_micros(instant)
        .to_string()
        .replace('Z', "+00:00")
}

fn row(id: u64, title: &str, author: &str, state: &str, age: u64) -> Value {
    let mut pr = Sandbox::pull_request(id, title);
    pr["author"]["display_name"] = json!(author);
    pr["state"] = json!(state);
    pr["updated_on"] = json!(updated_ago(age));
    pr
}

#[test]
fn list_prints_an_aligned_table() {
    let sandbox = Sandbox::new();
    sandbox.api.on(
        LIST,
        page(json!([
            row(12345, "Short", "Nguyễn Lan", "OPEN", 30),
            row(41, &"x".repeat(41), "Bo", "MERGED", 5 * 60 + 5),
            row(
                40,
                &format!("{}😀 tail", "y".repeat(38)),
                "Bo",
                "DECLINED",
                2 * 3600 + 5
            ),
            row(39, "🚀 Đăng nhập", "Bo", "SUPERSEDED", 3 * 86400 + 5),
        ])),
    );
    let outcome = sandbox.run(&["pr", "list"]);
    let rule = |n| "─".repeat(n);
    let lines: Vec<&str> = outcome.stdout.lines().collect();
    assert_eq!(
        lines[0],
        format!("  ID     {:40}  Author      Status      Updated", "Title")
    );
    assert_eq!(
        lines[1],
        format!(
            "  {}  {}  {}  {}  {}",
            rule(5),
            rule(40),
            rule(10),
            rule(10),
            rule(10)
        )
    );
    assert!(lines[2].starts_with(&format!(
        "  12345  {:40}  Nguyễn Lan  OPEN        3",
        "Short"
    )));
    assert_eq!(
        lines[3],
        format!(
            "  41     {}…  Bo          MERGED      5m ago",
            "x".repeat(39)
        )
    );
    assert_eq!(
        lines[4],
        format!(
            "  40     {}\u{fffd}…  Bo          DECLINED    2h ago",
            "y".repeat(38)
        )
    );
    assert_eq!(
        lines[5],
        format!(
            "  39     🚀 Đăng nhập{}  Bo          SUPERSEDED  3d ago",
            " ".repeat(28)
        )
    );
    assert_eq!(lines.len(), 6);
    assert_eq!(outcome.code, Some(0));
}

#[test]
fn list_sends_state_and_limit() {
    for (args, state, query, limit) in [
        (vec!["pr", "list"], Some("OPEN"), None, "20"),
        (
            vec!["pr", "list", "--state", "merged", "--limit", "50"],
            Some("MERGED"),
            None,
            "50",
        ),
        (
            vec!["pr", "list", "--state=declined", "--limit", "5x"],
            Some("DECLINED"),
            None,
            "5",
        ),
        (
            vec!["pr", "list", "--state", "all"],
            None,
            Some(r#"state IN ("OPEN", "MERGED", "DECLINED", "SUPERSEDED")"#),
            "20",
        ),
    ] {
        let sandbox = Sandbox::new();
        sandbox.api.on(LIST, page(json!([])));
        sandbox.run(&args).assert_ok("  No pull requests found.\n");
        let request = &sandbox.api.requests()[0];
        assert_eq!(request.param("state"), state);
        assert_eq!(request.param("q"), query);
        assert_eq!(request.param("pagelen"), Some(limit));
    }
}

#[test]
fn list_rejects_bad_options_before_any_request() {
    let sandbox = Sandbox::new();
    for limit in ["0", "-3", "abc", ""] {
        sandbox
            .run(&["pr", "list", "--limit", limit])
            .assert_fails("✗ --limit must be a positive integer");
    }
    assert_eq!(
        sandbox.run(&["pr", "list", "--state", "closed"]).code,
        Some(1)
    );
    assert_eq!(sandbox.run(&["pr", "nope"]).code, Some(1));
    assert_eq!(sandbox.run(&["pr"]).code, Some(1));
    assert_eq!(sandbox.run(&[]).code, Some(1));
    assert!(sandbox.api.requests().is_empty());
}

#[test]
fn workspace_and_repo_flags_work_before_and_after_the_subcommand() {
    for args in [
        ["pr", "--workspace", "other", "--repo", "app", "list"],
        ["pr", "list", "--workspace", "other", "--repo", "app"],
    ] {
        let sandbox = Sandbox::new();
        sandbox
            .api
            .on("GET /repositories/other/app/pullrequests", page(json!([])));
        sandbox.run(&args).assert_ok("  No pull requests found.\n");
    }
}

#[test]
fn one_flag_keeps_the_other_part_from_the_remote() {
    let sandbox = Sandbox::new();
    sandbox
        .api
        .on("GET /repositories/acme/app/pullrequests", page(json!([])));
    sandbox
        .run(&["pr", "--repo", " app ", "list"])
        .assert_ok("  No pull requests found.\n");
}

#[test]
fn empty_workspace_or_repo_is_rejected() {
    for flag in ["--workspace", "--repo"] {
        Sandbox::new()
            .run(&["pr", flag, " ", "list"])
            .assert_fails(&format!("✗ {flag} cannot be empty."));
    }
}

#[test]
fn remote_urls() {
    for url in [
        "https://bitbucket.org/acme/shop.git",
        "https://me@bitbucket.org/acme/shop",
        "http://bitbucket.org/acme/shop",
        "git@work.bitbucket.org:acme/shop.git",
        "git@bitbucket.org:acme/shop",
    ] {
        let sandbox = Sandbox::new();
        sandbox.git(&["remote", "set-url", "origin", url]);
        sandbox.api.on(LIST, page(json!([])));
        sandbox
            .run(&["pr", "list"])
            .assert_ok("  No pull requests found.\n");
    }
    for url in [
        "git@github.com:acme/shop.git",
        "https://bitbucket.org/acme",
        "ssh://git@bitbucket.org/acme/shop.git",
        "https://notbitbucket.org/acme/shop",
    ] {
        let sandbox = Sandbox::new();
        sandbox.git(&["remote", "set-url", "origin", url]);
        sandbox
            .run(&["pr", "list"])
            .assert_fails("✗ Remote origin is not a Bitbucket repository.");
    }
    let sandbox = Sandbox::new();
    sandbox.git(&["remote", "remove", "origin"]);
    sandbox
        .run(&["pr", "list"])
        .assert_fails("✗ Could not detect workspace/repo from git remote origin.");
}

#[test]
fn every_pr_command_needs_a_login() {
    let sandbox = Sandbox::logged_out();
    for args in [
        vec!["pr", "list"],
        vec!["pr", "view", "x"],
        vec!["pr", "diff", "1"],
        vec!["pr", "approve", "1"],
        vec!["pr", "decline", "1"],
        vec!["pr", "comment", "1", "hi", "--line", "2"],
        vec!["pr", "create", "--title", "t"],
        vec!["pr", "update", "1"],
    ] {
        sandbox
            .run(&args)
            .assert_fails("✗ Not logged in. Run: bitbucket auth login");
    }
}

#[test]
fn pull_request_ids_are_read_like_parse_int() {
    for command in ["view", "diff", "approve", "decline", "update"] {
        Sandbox::new()
            .run(&["pr", command, "abc"])
            .assert_fails("✗ Invalid PR ID: abc");
    }
    for id in ["42", "42abc", " 42", "+42", "42.9", "0x2A"] {
        let sandbox = Sandbox::new();
        sandbox.api.on(DIFF, Reply::Text("same".into()));
        let expected = if id == "0x2A" { 0 } else { 42 };
        sandbox.api.on(
            "GET /repositories/acme/shop/pullrequests/0/diff",
            Reply::Text("same".into()),
        );
        sandbox.run(&["pr", "diff", id]).assert_ok("same\n");
        assert_eq!(
            sandbox.api.request_lines(),
            [format!(
                "GET /repositories/acme/shop/pullrequests/{expected}/diff"
            )]
        );
    }
}

#[test]
fn view_prints_details() {
    let sandbox = Sandbox::new();
    let mut pr = Sandbox::pull_request(42, "Add login");
    pr["description"] = json!("Line one\n\nLine three");
    pr["reviewers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"display_name": "An", "uuid": "{an}"}));
    pr["participants"] = json!([
        {"user": {"display_name": "Minh"}, "approved": true},
        {"user": {"display_name": "An"}, "approved": false},
    ]);
    sandbox.api.on(PR, Reply::Json(200, pr)).on(
        DIFFSTAT,
        page(json!([{"lines_added": 10, "lines_removed": 2}, {"lines_added": 1, "lines_removed": 0}])),
    );
    sandbox.run(&["pr", "view", "42"]).assert_ok(concat!(
        "\n  #42  Add login\n  ─────────────────\n",
        "  Author:     Lan\n  Reviewers:  Minh, An\n  Approved:   Minh\n  Status:     OPEN      \n",
        "  Branch:     feature/login → main\n  Changes:    +11 -2  ·  2 files\n\n",
        "  Description:\n  Line one\n  \n  Line three\n\n",
    ));
    let stat = sandbox
        .api
        .requests()
        .into_iter()
        .find(|r| r.path.ends_with("diffstat"));
    assert_eq!(stat.unwrap().param("pagelen"), Some("2000"));
}

#[test]
fn view_handles_missing_parts() {
    let sandbox = Sandbox::new();
    let mut pr = Sandbox::pull_request(42, &"t".repeat(80));
    pr["description"] = Value::Null;
    pr["reviewers"] = json!([]);
    sandbox.api.on(PR, Reply::Json(200, pr)).on(
        DIFFSTAT,
        page(json!([{"lines_added": 1, "lines_removed": 0}])),
    );
    sandbox.run(&["pr", "view", "42"]).assert_ok(&format!(
        "\n  #42  {}\n  {}\n  Author:     Lan\n  Reviewers:  (none)\n  Approved:   (unknown)\n  Status:     OPEN      \n  Branch:     feature/login → main\n  Changes:    +1 -0  ·  1 file\n\n",
        "t".repeat(80),
        "─".repeat(60),
    ));
}

#[test]
fn api_errors_are_explained() {
    for (status, body, message) in [
        (401, json!({}), "401 Unauthorized"),
        (
            403,
            json!({}),
            "403 Forbidden: token missing required scopes.",
        ),
        (404, json!({}), "PR #42 not found."),
        (
            400,
            json!({"error": {"message": "Bad thing"}}),
            "Request failed with status 400",
        ),
        (503, json!({}), "Request failed with status 503"),
    ] {
        let sandbox = Sandbox::new();
        sandbox.api.on(DIFF, Reply::Json(status, body.clone()));
        sandbox
            .run(&["pr", "diff", "42"])
            .assert_fails(&format!("✖ {message}"));
    }
    let sandbox = Sandbox::new();
    let detail = json!({"error": {"message": "Bad thing"}});
    sandbox
        .api
        .on(LIST, Reply::Json(400, detail))
        .on(LIST, Reply::Json(404, json!({})));
    sandbox
        .run(&["pr", "list"])
        .assert_fails("✖ 400: Bad thing");
    sandbox.run(&["pr", "list"]).assert_fails("✖ Not found.");
}

#[test]
fn diff_follows_a_redirect_and_keeps_the_login() {
    let sandbox = Sandbox::new();
    let target = "/2.0/repositories/acme/shop/diff/a..b?from_pullrequest_id=42";
    sandbox.api.on(DIFF, Reply::Redirect(target.into())).on(
        "GET /repositories/acme/shop/diff/a..b",
        Reply::Text("--- a\n+++ b\n@@ -1 +1 @@\n-x\n+y\n".into()),
    );
    sandbox
        .run(&["pr", "diff", "42"])
        .assert_ok("--- a\n+++ b\n@@ -1 +1 @@\n-x\n+y\n\n");
    let requests = sandbox.api.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[1].authorization.is_some());
    assert_eq!(requests[0].authorization, requests[1].authorization);
}

#[test]
fn diff_prints_more_than_ten_megabytes() {
    let sandbox = Sandbox::new();
    let diff = "+0123456789abcde\n".repeat(700_000);
    sandbox.api.on(DIFF, Reply::Text(diff.clone()));
    let outcome = sandbox.run(&["pr", "diff", "42"]);
    assert_eq!(outcome.code, Some(0));
    assert_eq!(outcome.stdout.len(), diff.len() + 1);
}

#[test]
fn no_server_means_a_connection_error() {
    Sandbox::new()
        .with_env("BITBUCKET_API_URL", "http://127.0.0.1:1/2.0")
        .run(&["pr", "list"])
        .assert_fails("✖ Connection failed. Check your network connection.");
}

#[test]
fn diff_replaces_bytes_that_are_not_utf8() {
    let sandbox = Sandbox::new();
    sandbox.api.on(DIFF, Reply::Bytes(b"+caf\xe9".to_vec()));
    sandbox
        .run(&["pr", "diff", "42"])
        .assert_ok("+caf\u{fffd}\n");
}

#[test]
fn a_repeated_flag_keeps_the_last_value() {
    let sandbox = Sandbox::new();
    sandbox.api.on(LIST, page(json!([])));
    sandbox
        .run(&["pr", "list", "--limit", "5", "--limit", "7"])
        .assert_ok("  No pull requests found.\n");
    assert_eq!(sandbox.api.requests()[0].param("pagelen"), Some("7"));
}

#[test]
fn version_prints_only_the_number() {
    for flag in ["--version", "-V"] {
        let outcome = Sandbox::new().run(&[flag]);
        assert_eq!(outcome.code, Some(0));
        let version = outcome.stdout.strip_suffix('\n').unwrap();
        assert!(
            version.split('.').all(|part| part.parse::<u32>().is_ok()),
            "{version}"
        );
    }
}
