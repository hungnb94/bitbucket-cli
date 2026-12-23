use base64::{Engine, prelude::BASE64_STANDARD};
use contract::{Reply, Sandbox};
use serde_json::json;
use std::os::unix::fs::PermissionsExt;

const SAVED_BY_1_2_1: &str =
    "{\n\t\"email\": \"saved@example.com\",\n\t\"apiToken\": \"saved-token\"\n}";
const WHOAMI: &str = "\n  Username:     jdoe\n  Display name: Jane Doe\n  Account ID:   557058:1\n";

fn jane() -> Reply {
    Reply::Json(
        200,
        json!({"username": "jdoe", "display_name": "Jane Doe", "account_id": "557058:1"}),
    )
}

fn basic(credentials: &str) -> Option<String> {
    Some(format!("Basic {}", BASE64_STANDARD.encode(credentials)))
}

#[test]
fn whoami_reads_the_file_saved_by_1_2_1() {
    let sandbox = Sandbox::logged_out();
    sandbox.write_config(SAVED_BY_1_2_1);
    sandbox.api.on("GET /user", jane());
    sandbox.run(&["auth", "whoami"]).assert_ok(WHOAMI);
    assert_eq!(
        sandbox.api.requests()[0].authorization,
        basic("saved@example.com:saved-token")
    );
}

#[test]
fn environment_wins_over_the_file() {
    let sandbox = Sandbox::new();
    sandbox.write_config(SAVED_BY_1_2_1);
    sandbox.api.on("GET /user", jane());
    sandbox.run(&["auth", "whoami"]).assert_ok(WHOAMI);
    assert_eq!(
        sandbox.api.requests()[0].authorization,
        basic("user@example.com:env-token")
    );
}

#[test]
fn a_lone_environment_variable_is_ignored() {
    let sandbox = Sandbox::logged_out().with_env("BITBUCKET_EMAIL", "user@example.com");
    sandbox
        .run(&["auth", "whoami"])
        .assert_fails("✗ Not logged in. Run: bitbucket auth login");
}

#[test]
fn whoami_prints_undefined_for_a_missing_username() {
    let sandbox = Sandbox::new();
    sandbox.api.on(
        "GET /user",
        Reply::Json(200, json!({"display_name": "Jane"})),
    );
    sandbox.run(&["auth", "whoami"]).assert_ok(
        "\n  Username:     undefined\n  Display name: Jane\n  Account ID:   undefined\n",
    );
}

#[test]
fn whoami_explains_http_errors() {
    for (status, message) in [
        (401, "401 Unauthorized"),
        (
            403,
            "403 Forbidden: token missing required scopes, check your token scopes",
        ),
        (404, "Request failed with status 404"),
        (500, "Request failed with status 500"),
    ] {
        let sandbox = Sandbox::new();
        sandbox.api.on(
            "GET /user",
            Reply::Json(status, json!({"error": {"message": "ignored"}})),
        );
        sandbox
            .run(&["auth", "whoami"])
            .assert_fails(&format!("✖ Failed to fetch user info: {message}"));
    }
}

#[test]
fn login_with_flags_saves_a_private_file_that_1_2_1_can_read() {
    let sandbox = Sandbox::logged_out();
    sandbox.api.on("GET /user", jane());
    let path = sandbox.config_path();
    sandbox
        .run(&[
            "auth",
            "login",
            "--email",
            "saved@example.com",
            "--token",
            "saved-token",
        ])
        .assert_ok(&format!("✓ Credentials saved to {}\n", path.display()))
        .assert_status("✔ Verified — welcome Jane Doe");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), SAVED_BY_1_2_1);
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn login_failure_saves_nothing() {
    let sandbox = Sandbox::logged_out();
    sandbox.api.on("GET /user", Reply::Json(401, json!({})));
    let outcome = sandbox.run(&[
        "auth",
        "login",
        "--email",
        "a@example.com",
        "--token",
        "bad",
    ]);
    outcome.assert_fails("✖ Verification failed — 401 Unauthorized");
    assert_eq!(
        outcome.stdout,
        "  Check your email and API token, then run bitbucket auth login\n"
    );
    assert!(!sandbox.config_path().exists());
}

#[test]
fn login_needs_both_flags() {
    for flag in ["--email", "--token"] {
        Sandbox::logged_out()
            .run(&["auth", "login", flag, "x"])
            .assert_fails("✗ --email and --token must be used together");
    }
}

#[test]
fn login_yes_replaces_saved_credentials() {
    let sandbox = Sandbox::logged_out();
    sandbox.write_config("{\"email\":\"old@example.com\",\"apiToken\":\"old\"}");
    sandbox.api.on("GET /user", jane());
    sandbox
        .run(&[
            "auth",
            "login",
            "--email",
            "saved@example.com",
            "--token",
            "saved-token",
            "-y",
        ])
        .assert_status("✔ Verified — welcome Jane Doe");
    let saved = std::fs::read_to_string(sandbox.config_path()).unwrap();
    assert_eq!(saved, SAVED_BY_1_2_1);
}

#[test]
fn login_and_logout_refuse_environment_credentials() {
    let sandbox = Sandbox::new();
    sandbox.run(&["auth", "login"]).assert_fails("✗ Credentials are set via environment variables (BITBUCKET_EMAIL, BITBUCKET_API_TOKEN). Unset them to use auth login.");
    sandbox.run(&["auth", "logout"]).assert_fails("✗ Credentials are set via environment variables. Unset BITBUCKET_EMAIL and BITBUCKET_API_TOKEN from your shell to log out.");
}

#[test]
fn logout_removes_the_file() {
    let sandbox = Sandbox::logged_out();
    sandbox.write_config(SAVED_BY_1_2_1);
    let path = sandbox.config_path();
    sandbox
        .run(&["auth", "logout", "--yes"])
        .assert_ok(&format!("✓ Removed {}\n", path.display()));
    assert!(!path.exists());
    sandbox
        .run(&["auth", "logout", "-y"])
        .assert_fails("✗ Not logged in.");
}

#[test]
fn api_url_override_cannot_send_the_token_elsewhere() {
    Sandbox::new()
        .with_env("BITBUCKET_API_URL", "http://127.0.0.1:80@example.invalid/2.0")
        .run(&["auth", "whoami"])
        .assert_fails("✖ Failed to fetch user info: BITBUCKET_API_URL must look like http://127.0.0.1:<port>/<path>.");
}

#[test]
fn logout_reads_a_piped_answer() {
    for (answer, removed) in [
        ("y\n", true),
        ("Yes\n", true),
        ("n\n", false),
        ("maybe\n", false),
        ("\n", false),
        ("", false),
    ] {
        let sandbox = Sandbox::logged_out();
        sandbox.write_config(SAVED_BY_1_2_1);
        let outcome = sandbox.run_with_input(&["auth", "logout"], answer);
        assert_eq!(outcome.code, Some(0));
        assert_eq!(!sandbox.config_path().exists(), removed, "{answer:?}");
    }
}
