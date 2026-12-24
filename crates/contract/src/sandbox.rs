use crate::FakeBitbucket;
use rexpect::session::PtySession;
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use tempfile::TempDir;

const PROMPT_TIMEOUT_MS: u64 = 10_000;

pub struct Outcome {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Outcome {
    #[track_caller]
    pub fn assert_ok(&self, stdout: &str) -> &Self {
        assert_eq!(self.code, Some(0), "stderr: {}", self.stderr);
        assert_eq!(self.stdout, stdout);
        self
    }

    #[track_caller]
    pub fn assert_fails(&self, last_error_line: &str) -> &Self {
        assert_eq!(self.stderr.lines().last(), Some(last_error_line));
        assert_eq!(self.code, Some(1));
        self
    }

    #[track_caller]
    pub fn assert_status(&self, last_status_line: &str) -> &Self {
        assert_eq!(self.stderr.lines().last(), Some(last_status_line));
        assert_eq!(self.code, Some(0));
        self
    }
}

/// An isolated home folder, a git repository, and a fake Bitbucket for one test.
pub struct Sandbox {
    pub api: FakeBitbucket,
    home: TempDir,
    repo: TempDir,
    env: Vec<(String, String)>,
}

impl Sandbox {
    pub fn logged_out() -> Self {
        let api = FakeBitbucket::start();
        let sandbox = Self {
            env: vec![("BITBUCKET_API_URL".into(), api.url())],
            api,
            home: TempDir::new().unwrap(),
            repo: TempDir::new().unwrap(),
        };
        sandbox.git(&["init", "-q", "-b", "main"]);
        sandbox.git(&["commit", "-q", "--allow-empty", "-m", "init"]);
        sandbox.git(&["remote", "add", "origin", "git@bitbucket.org:acme/shop.git"]);
        sandbox.git(&["switch", "-q", "-c", "feature/login"]);
        sandbox
    }

    pub fn new() -> Self {
        Self::logged_out()
            .with_env("BITBUCKET_EMAIL", "user@example.com")
            .with_env("BITBUCKET_API_TOKEN", "env-token")
    }

    pub fn with_env(mut self, name: &str, value: &str) -> Self {
        self.env.retain(|(key, _)| key != name);
        self.env.push((name.into(), value.into()));
        self
    }

    pub fn git(&self, args: &[&str]) {
        let status = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .current_dir(self.repo.path())
            .env("HOME", self.home.path())
            .status()
            .unwrap();
        assert!(status.success());
    }

    pub fn config_path(&self) -> PathBuf {
        self.home.path().join(".config/bitbucket-cli/config.json")
    }

    pub fn write_config(&self, text: &str) {
        std::fs::create_dir_all(self.config_path().parent().unwrap()).unwrap();
        std::fs::write(self.config_path(), text).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(cli_binary());
        command
            .args(args)
            .current_dir(self.repo.path())
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap())
            .env("HOME", self.home.path())
            .envs(self.env.iter().map(|(key, value)| (key, value)));
        command
    }

    pub fn run(&self, args: &[&str]) -> Outcome {
        outcome(self.command(args).stdin(Stdio::null()).output().unwrap())
    }

    pub fn run_with_input(&self, args: &[&str], input: &str) -> Outcome {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        drop(stdin);
        outcome(child.wait_with_output().unwrap())
    }

    pub fn run_in_terminal(&self, args: &[&str]) -> PtySession {
        let mut command = self.command(args);
        command.env("TERM", "xterm-256color");
        rexpect::session::spawn_command(command, Some(PROMPT_TIMEOUT_MS)).unwrap()
    }
}

impl Default for Sandbox {
    fn default() -> Self {
        Self::new()
    }
}

impl Sandbox {
    pub fn pull_request(id: u64, title: &str) -> Value {
        json!({
            "id": id,
            "title": title,
            "author": {"display_name": "Lan", "uuid": "{author}", "account_id": "author-id"},
            "state": "OPEN",
            "updated_on": "2024-01-01T00:00:00.000000+00:00",
            "description": "Adds login",
            "reviewers": [{"display_name": "Minh", "uuid": "{minh}", "account_id": "minh-id"}],
            "source": {"branch": {"name": "feature/login"}},
            "destination": {"branch": {"name": "main"}},
            "close_source_branch": false,
            "links": {"html": {"href": format!("https://bitbucket.org/acme/shop/pull-requests/{id}")}}
        })
    }
}

fn outcome(output: Output) -> Outcome {
    Outcome {
        code: output.status.code(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

/// `BITBUCKET_BIN`, or a fresh debug build of this workspace.
pub fn cli_binary() -> &'static Path {
    static BINARY: OnceLock<PathBuf> = OnceLock::new();
    BINARY.get_or_init(|| {
        if let Some(path) = std::env::var_os("BITBUCKET_BIN") {
            return path.into();
        }
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let status = Command::new(env!("CARGO"))
            .args(["build", "--quiet", "--package", "bitbucket"])
            .current_dir(&workspace)
            .status()
            .unwrap();
        assert!(
            status.success(),
            "the CLI must build before it can be tested"
        );
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map_or_else(|| workspace.join("target"), PathBuf::from);
        target.join("debug/bitbucket").canonicalize().unwrap()
    })
}
