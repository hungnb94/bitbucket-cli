use contract::{Reply, Sandbox};
use serde_json::{Value, json};

const PRS: &str = "POST /repositories/acme/shop/pullrequests";
const GET_PR: &str = "GET /repositories/acme/shop/pullrequests/42";
const PUT_PR: &str = "PUT /repositories/acme/shop/pullrequests/42";
const COMMENTS: &str = "POST /repositories/acme/shop/pullrequests/42/comments";
const DEFAULTS: &str = "GET /repositories/acme/shop/effective-default-reviewers";
const LINK: &str = "https://bitbucket.org/acme/shop/pull-requests/42";
const AN: &str = "{aaaaaaaa-0000-0000-0000-000000000001}";
const ACCOUNT: &str = "557058:aaaaaaaa-0000-0000-0000-000000000002";

fn ok(value: Value) -> Reply {
    Reply::Json(200, value)
}

fn sandbox_with_pr() -> Sandbox {
    let sandbox = Sandbox::new();
    let pr = Sandbox::pull_request(42, "Add login");
    sandbox
        .api
        .on(GET_PR, ok(pr.clone()))
        .on(PUT_PR, ok(pr.clone()))
        .on(PRS, Reply::Json(201, pr));
    sandbox
}

fn sent_body(sandbox: &Sandbox) -> Value {
    sandbox.api.requests().last().unwrap().body.clone().unwrap()
}

fn user(uuid: &str, name: &str) -> Value {
    json!({"user": {"uuid": uuid, "display_name": name}})
}

#[test]
fn approve_and_decline_with_yes_send_one_request() {
    for (command, done) in [("approve", "approved"), ("decline", "declined")] {
        let sandbox = Sandbox::new();
        let line = format!("POST /repositories/acme/shop/pullrequests/42/{command}");
        sandbox.api.on(&line, ok(json!({})));
        sandbox
            .run(&["pr", command, "42", "--yes"])
            .assert_ok("")
            .assert_status(&format!("✔ PR #42 {done}"));
        assert_eq!(sandbox.api.request_lines(), [line]);
        let length = sandbox.api.requests()[0].content_length.clone();
        assert_eq!(length.as_deref(), Some("0"));
        sandbox
            .run(&["pr", command, "7", "-y"])
            .assert_fails(&format!(
                "✖ 500: unexpected POST /repositories/acme/shop/pullrequests/7/{command}"
            ));
    }
}

#[test]
fn approve_without_an_answer_changes_nothing() {
    let sandbox = sandbox_with_pr();
    assert_eq!(sandbox.run(&["pr", "approve", "42"]).code, Some(0));
    assert_eq!(sandbox.api.request_lines(), [GET_PR]);
}

#[test]
fn comment_posts_text() {
    let sandbox = Sandbox::new();
    sandbox.api.on(COMMENTS, Reply::Json(201, json!({})));
    sandbox
        .run(&["pr", "comment", "42", "Looks \"good\" 👍"])
        .assert_ok("")
        .assert_status("✔ Comment posted on PR #42");
    assert_eq!(
        sent_body(&sandbox),
        json!({"content": {"raw": "Looks \"good\" 👍"}})
    );
}

#[test]
fn comment_posts_inline() {
    let sandbox = Sandbox::new();
    sandbox.api.on(COMMENTS, Reply::Json(201, json!({})));
    sandbox
        .run(&[
            "pr", "comment", "42", "nit", "--file", "src/a.rs", "--line", "10x",
        ])
        .assert_status("✔ Inline comment posted on src/a.rs:10");
    assert_eq!(
        sent_body(&sandbox),
        json!({"content": {"raw": "nit"}, "inline": {"path": "src/a.rs", "to": 10}})
    );
}

#[test]
fn comment_rejects_bad_inline_options() {
    let together = "✗ --file and --line must be used together.";
    let positive = "✗ --line must be a positive integer.";
    for (options, message) in [
        (vec!["--file", "a"], together),
        (vec!["--line", "1"], together),
        (vec!["--file", "", "--line", "1"], together),
        (vec!["--file", "a", "--line", "0"], positive),
        (vec!["--file", "a", "--line", "x"], positive),
    ] {
        let mut args = vec!["pr", "comment", "42", "hi"];
        args.extend(options);
        Sandbox::new().run(&args).assert_fails(message);
    }
}

#[test]
fn create_uses_the_current_branch_and_main() {
    let sandbox = sandbox_with_pr();
    sandbox
        .run(&["pr", "create", "--title", "Add login", "--yes"])
        .assert_ok("")
        .assert_status(&format!("✔ PR #42 created: {LINK}"));
    assert_eq!(
        sent_body(&sandbox),
        json!({
            "title": "Add login",
            "source": {"branch": {"name": "feature/login"}},
            "destination": {"branch": {"name": "main"}},
        })
    );
}

#[test]
fn create_sends_every_option() {
    let sandbox = sandbox_with_pr();
    sandbox
        .run(&[
            "pr",
            "create",
            "--title",
            "T",
            "--source",
            " dev ",
            "--target",
            "release",
            "--description",
            "",
            "-y",
        ])
        .assert_status(&format!("✔ PR #42 created: {LINK}"));
    assert_eq!(
        sent_body(&sandbox),
        json!({
            "title": "T",
            "source": {"branch": {"name": "dev"}},
            "destination": {"branch": {"name": "release"}},
            "description": "",
        })
    );
}

#[test]
fn create_falls_back_to_master_then_asks_for_a_target() {
    let sandbox = sandbox_with_pr();
    sandbox.git(&["branch", "-m", "main", "master"]);
    sandbox
        .run(&["pr", "create", "--title", "T", "-y"])
        .assert_ok("");
    assert_eq!(
        sent_body(&sandbox)["destination"]["branch"]["name"],
        "master"
    );
    sandbox.git(&["branch", "-m", "master", "trunk"]);
    sandbox
        .run(&["pr", "create", "--title", "T", "-y"])
        .assert_fails("✗ Could not detect default target branch. Use --target <branch>.");
}

#[test]
fn create_finds_main_on_a_remote() {
    let sandbox = sandbox_with_pr();
    sandbox.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    sandbox.git(&["branch", "-m", "main", "master"]);
    sandbox
        .run(&["pr", "create", "--title", "T", "-y"])
        .assert_ok("");
    assert_eq!(sent_body(&sandbox)["destination"]["branch"]["name"], "main");
}

#[test]
fn create_rejects_bad_branches() {
    for (options, message) in [
        (["--source", " "], "✗ --source branch name cannot be empty."),
        (["--target", ""], "✗ --target branch name cannot be empty."),
        (
            ["--target", "feature/login"],
            "✗ Source and target branch must be different.",
        ),
    ] {
        let mut args = vec!["pr", "create", "--title", "T", "-y"];
        args.extend(options);
        Sandbox::new().run(&args).assert_fails(message);
    }
    let sandbox = Sandbox::new();
    sandbox.git(&["checkout", "-q", "--detach"]);
    sandbox
        .run(&["pr", "create", "--title", "T"])
        .assert_fails("✗ Could not detect current branch. Are you in a git repo?");
    assert_eq!(sandbox.run(&["pr", "create"]).code, Some(1));
}

#[test]
fn create_explains_api_failures() {
    for (status, body, message) in [
        (409, json!({}), "A PR already exists for this branch."),
        (
            400,
            json!({"error": {"message": "No changes"}}),
            "400: No changes",
        ),
        (404, json!({}), "Not found."),
        (
            200,
            json!({"id": 1}),
            "Unexpected response from Bitbucket API.",
        ),
    ] {
        let sandbox = Sandbox::new();
        sandbox.api.on(PRS, Reply::Json(status, body.clone()));
        sandbox
            .run(&["pr", "create", "--title", "T", "-y"])
            .assert_fails(&format!("✖ {message}"));
    }
}

#[test]
fn create_merges_default_and_explicit_reviewers_without_the_author() {
    let sandbox = sandbox_with_pr();
    let next = format!(
        "{}/repositories/acme/shop/effective-default-reviewers?page=2",
        sandbox.api.url()
    );
    sandbox
        .api
        .on(
            "GET /user",
            ok(json!({"uuid": "{me}", "display_name": "Me"})),
        )
        .on(
            DEFAULTS,
            ok(json!({"values": [user("{me}", "Me"), user("{minh}", "Minh")], "next": next})),
        )
        .on(DEFAULTS, ok(json!({"values": [user(AN, "An")]})));
    sandbox
        .run(&[
            "pr",
            "create",
            "--title",
            "T",
            "-y",
            "--default-reviewers",
            "--reviewer",
            "AAAAAAAA-0000-0000-0000-000000000001",
            "--reviewer",
            ACCOUNT,
        ])
        .assert_status(&format!("✔ PR #42 created: {LINK}"));
    assert_eq!(
        sent_body(&sandbox)["reviewers"],
        json!([{"uuid": "{minh}"}, {"uuid": AN}, {"account_id": ACCOUNT}])
    );
    assert_eq!(sandbox.api.requests()[0].param("pagelen"), Some("100"));
}

#[test]
fn create_stops_after_ten_pages_of_default_reviewers() {
    let sandbox = sandbox_with_pr();
    let next = format!(
        "{}/repositories/acme/shop/effective-default-reviewers",
        sandbox.api.url()
    );
    sandbox
        .api
        .on(DEFAULTS, ok(json!({"values": [], "next": next})));
    sandbox
        .run(&["pr", "create", "--title", "T", "-y", "--default-reviewers"])
        .assert_fails("✖ Too many pages of default reviewers.");
    assert_eq!(sandbox.api.requests().len(), 10);
}

#[test]
fn explicit_reviewers_work_without_permission_to_read_the_user() {
    let sandbox = sandbox_with_pr();
    sandbox.api.on("GET /user", Reply::Json(403, json!({})));
    sandbox
        .run(&["pr", "create", "--title", "T", "-y", "--reviewer", AN])
        .assert_status(&format!("✔ PR #42 created: {LINK}"));
    sandbox.api.on(DEFAULTS, ok(json!({"values": []})));
    sandbox
        .run(&["pr", "create", "--title", "T", "-y", "--default-reviewers"])
        .assert_fails("✖ 403 Forbidden: token missing required scopes.");
}

#[test]
fn invalid_reviewers_stop_before_any_request() {
    let sandbox = sandbox_with_pr();
    for (reviewer, message) in [
        (
            "lan",
            "✖ Invalid reviewer ID \"lan\". Use a uuid or an account_id.",
        ),
        (" ", "✖ Reviewer ID cannot be empty."),
    ] {
        sandbox
            .run(&["pr", "create", "--title", "T", "-y", "--reviewer", reviewer])
            .assert_fails(message);
    }
    assert!(sandbox.api.requests().is_empty());
}

#[test]
fn update_without_flags_only_reads() {
    let sandbox = sandbox_with_pr();
    sandbox.run(&["pr", "update", "42"]).assert_ok(concat!(
        "\n  Title:       Add login\n  Description: Adds login\n\n",
        "Run with flags to update, e.g.:\n  --title \"New title\"\n",
        "  --description \"New description\"\n  --default-reviewers\n",
    ));
    assert_eq!(sandbox.api.request_lines(), [GET_PR]);
}

#[test]
fn update_sends_changed_fields_and_always_the_title() {
    for (options, body) in [
        (vec!["--title", " New "], json!({"title": "New"})),
        (
            vec!["--description", ""],
            json!({"title": "Add login", "description": ""}),
        ),
        (
            vec!["--title", "Add login", "--description", "D"],
            json!({"title": "Add login", "description": "D"}),
        ),
    ] {
        let sandbox = sandbox_with_pr();
        let mut args = vec!["pr", "update", "42", "--yes"];
        args.extend(options);
        sandbox
            .run(&args)
            .assert_ok("")
            .assert_status(&format!("✔ PR #42 updated: {LINK}"));
        assert_eq!(sent_body(&sandbox), body);
    }
}

#[test]
fn update_skips_unchanged_values() {
    let sandbox = sandbox_with_pr();
    sandbox
        .run(&[
            "pr",
            "update",
            "42",
            "--title",
            "Add login",
            "--description",
            "Adds login",
        ])
        .assert_ok("Nothing to update.\n");
    sandbox
        .run(&["pr", "update", "42", "--title", " "])
        .assert_fails("✗ --title cannot be empty.");
    assert_eq!(sandbox.api.request_lines(), [GET_PR]);
}

#[test]
fn update_adds_reviewers_and_keeps_existing_ones() {
    let sandbox = sandbox_with_pr();
    sandbox.api.on(
        DEFAULTS,
        ok(json!({"values": [user("{author}", "Lan"), user("{minh}", "Minh"), user(AN, "An")]})),
    );
    sandbox
        .run(&["pr", "update", "42", "--default-reviewers", "-y"])
        .assert_status(&format!("✔ PR #42 updated: {LINK}"));
    assert_eq!(
        sent_body(&sandbox),
        json!({"title": "Add login", "reviewers": [{"uuid": "{minh}"}, {"uuid": AN}]})
    );
    assert!(
        !sandbox
            .api
            .request_lines()
            .contains(&"GET /user".to_owned())
    );
}

#[test]
fn update_with_only_existing_reviewers_has_nothing_to_do() {
    let sandbox = sandbox_with_pr();
    sandbox
        .api
        .on(DEFAULTS, ok(json!({"values": [user("{minh}", "Minh")]})));
    sandbox
        .run(&["pr", "update", "42", "--default-reviewers", "-y"])
        .assert_ok("Nothing to update.\n");
}
