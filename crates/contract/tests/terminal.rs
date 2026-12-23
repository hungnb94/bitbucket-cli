use contract::{Reply, Sandbox};
use nix::sys::wait::WaitStatus;
use rexpect::session::PtySession;
use serde_json::json;

const GET_PR: &str = "GET /repositories/acme/shop/pullrequests/42";
const APPROVE: &str = "POST /repositories/acme/shop/pullrequests/42/approve";

/// rexpect maps each byte to one char, so text must be compared in that form.
fn as_rexpect_reads(text: &str) -> String {
    text.bytes().map(char::from).collect()
}

fn as_utf8(output: &str) -> String {
    let bytes: Vec<u8> = output.chars().map(|c| c as u8).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn expect(session: &mut PtySession, text: &str) {
    session.exp_string(&as_rexpect_reads(text)).unwrap();
}

fn finish(mut session: PtySession) -> (String, i32) {
    let output = as_utf8(&session.exp_eof().unwrap());
    match session.process().wait().unwrap() {
        WaitStatus::Exited(_, code) => (output, code),
        other => panic!("unexpected end: {other:?}, output: {output:?}"),
    }
}

fn sandbox_with_pr() -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox
        .api
        .on(
            GET_PR,
            Reply::Json(200, Sandbox::pull_request(42, "Add login")),
        )
        .on(APPROVE, Reply::Json(200, json!({})));
    sandbox
}

#[test]
fn approve_asks_and_accepts_yes() {
    let sandbox = sandbox_with_pr();
    let mut session = sandbox.run_in_terminal(&["pr", "approve", "42"]);
    expect(&mut session, "Approve PR #42 \"Add login\"?");
    expect(&mut session, "(y/N)");
    session.send_line("y").unwrap();
    let (output, code) = finish(session);
    assert!(output.contains("PR #42 approved"), "{output}");
    assert_eq!(code, 0);
    assert_eq!(sandbox.api.request_lines(), [GET_PR, APPROVE]);
}

#[test]
fn approve_defaults_to_no() {
    for answer in ["", "n"] {
        let sandbox = sandbox_with_pr();
        let mut session = sandbox.run_in_terminal(&["pr", "approve", "42"]);
        expect(&mut session, "(y/N)");
        session.send_line(answer).unwrap();
        let (output, code) = finish(session);
        assert!(output.contains("Cancelled."), "{output}");
        assert_eq!(code, 0);
        assert_eq!(sandbox.api.request_lines(), [GET_PR]);
    }
}

#[test]
fn ctrl_c_leaves_quietly() {
    let sandbox = sandbox_with_pr();
    let mut session = sandbox.run_in_terminal(&["pr", "approve", "42"]);
    expect(&mut session, "(y/N)");
    session.send_control('c').unwrap();
    let (output, code) = finish(session);
    assert!(!output.contains('✖'), "{output}");
    assert_eq!(code, 0);
    assert_eq!(sandbox.api.request_lines(), [GET_PR]);
}

#[test]
fn create_shows_a_summary_first() {
    let sandbox = Sandbox::new();
    let mut session = sandbox.run_in_terminal(&["pr", "create", "--title", "Add login"]);
    for text in [
        "  Title:   Add login",
        "  Source:  feature/login → main",
        "  Desc:    (none)",
        "  Reviewers: (none)",
        "Create PR?",
        "(y/N)",
    ] {
        expect(&mut session, text);
    }
    session.send_line("n").unwrap();
    let (output, code) = finish(session);
    assert!(output.contains("Cancelled."), "{output}");
    assert_eq!(code, 0);
    assert!(sandbox.api.requests().is_empty());
}

#[test]
fn update_shows_old_and_new_values() {
    let sandbox = sandbox_with_pr();
    let long = "d".repeat(81);
    let mut session = sandbox.run_in_terminal(&[
        "pr",
        "update",
        "42",
        "--title",
        "New",
        "--description",
        &long,
    ]);
    expect(
        &mut session,
        "  Title:       \u{1b}[2mAdd login\u{1b}[22m → New",
    );
    expect(
        &mut session,
        "  Description: \u{1b}[2mAdds login\u{1b}[22m → ",
    );
    expect(&mut session, &format!("{}…", "d".repeat(80)));
    expect(&mut session, "Update PR #42?");
    expect(&mut session, "(y/N)");
    session.send_line("n").unwrap();
    assert_eq!(finish(session).1, 0);
    assert_eq!(sandbox.api.request_lines(), [GET_PR]);
}

#[test]
fn login_prompts_for_email_and_a_hidden_token() {
    let sandbox = Sandbox::logged_out();
    sandbox.api.on(
        "GET /user",
        Reply::Json(200, json!({"display_name": "Jane"})),
    );
    let mut session = sandbox.run_in_terminal(&["auth", "login"]);
    expect(&mut session, "You need to create an API token on Atlassian");
    expect(&mut session, "Email:");
    session.send_line(" jane@example.com ").unwrap();
    expect(&mut session, "API token:");
    session.send_line("s3cret-token").unwrap();
    let (output, code) = finish(session);
    assert!(!output.contains("s3cret-token"), "{output}");
    assert!(output.contains("Verified — welcome Jane"), "{output}");
    assert_eq!(code, 0);
    let saved = std::fs::read_to_string(sandbox.config_path()).unwrap();
    assert_eq!(
        saved,
        "{\n\t\"email\": \"jane@example.com\",\n\t\"apiToken\": \"s3cret-token\"\n}"
    );
}

#[test]
fn login_again_and_logout_default_to_no() {
    let sandbox = Sandbox::logged_out();
    let saved = "{\"email\":\"jane@example.com\",\"apiToken\":\"t\"}";
    sandbox.write_config(saved);
    for (command, question) in [
        (
            "login",
            "Already logged in as jane@example.com. Re-authenticate?",
        ),
        ("logout", "Remove saved credentials?"),
    ] {
        let mut session = sandbox.run_in_terminal(&["auth", command]);
        expect(&mut session, question);
        expect(&mut session, "(y/N)");
        session.send_line("").unwrap();
        assert_eq!(finish(session).1, 0);
        assert_eq!(
            std::fs::read_to_string(sandbox.config_path()).unwrap(),
            saved
        );
    }
}

#[test]
fn colors_appear_in_a_terminal() {
    let sandbox = Sandbox::new();
    sandbox.api.on(
        "GET /repositories/acme/shop/pullrequests/42/diff",
        Reply::Text("+++ b\n@@ -1 +1 @@\n-x\n+y".into()),
    );
    let (output, _) = finish(sandbox.run_in_terminal(&["pr", "diff", "42"]));
    let expected = "+++ b\r\n\u{1b}[36m@@ -1 +1 @@\u{1b}[39m\r\n\u{1b}[31m-x\u{1b}[39m\r\n\u{1b}[32m+y\u{1b}[39m";
    assert!(output.contains(expected), "{output:?}");
}

#[test]
fn ctrl_c_at_login_fails_and_saves_nothing() {
    let sandbox = Sandbox::logged_out();
    let mut session = sandbox.run_in_terminal(&["auth", "login"]);
    expect(&mut session, "Email:");
    session.send_control('c').unwrap();
    assert_eq!(finish(session).1, 1);
    assert!(!sandbox.config_path().exists());
}
