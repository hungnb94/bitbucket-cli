use contract::{Reply, Sandbox};
use serde_json::json;

const APPROVE: &str = "POST /repositories/acme/shop/pullrequests/42/approve";

#[test]
fn a_timed_out_request_is_retried_once() {
    let sandbox = Sandbox::new();
    sandbox
        .api
        .on(APPROVE, Reply::Hang)
        .on(APPROVE, Reply::Json(200, json!({})));
    sandbox
        .run(&["pr", "approve", "42", "-y"])
        .assert_status("✔ PR #42 approved");
    assert_eq!(sandbox.api.request_lines(), [APPROVE, APPROVE]);
}

#[test]
fn two_timeouts_fail() {
    let sandbox = Sandbox::new();
    sandbox.api.on(APPROVE, Reply::Hang);
    sandbox
        .run(&["pr", "approve", "42", "-y"])
        .assert_fails("✖ Connection failed after retry.");
    assert_eq!(sandbox.api.requests().len(), 2);
}

#[test]
fn whoami_reports_two_timeouts() {
    let sandbox = Sandbox::new();
    sandbox.api.on("GET /user", Reply::Hang);
    sandbox.run(&["auth", "whoami"]).assert_fails(
        "✖ Failed to fetch user info: Connection failed after retry. Check your network connection.",
    );
}
