//! Release checks that CI runs with `cargo xtask <command>`.

mod bump;
mod manifest;
mod release_guard;
mod version_check;

use std::process::{Command, ExitCode};

const USAGE: &str = "Usage:
  cargo xtask version
  cargo xtask version-check [--pr-manifest <Cargo.toml>] [--report-file <path>]
  cargo xtask release-guard --since <sha> [--until <sha>]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| {
        let at = args.iter().position(|arg| arg == name)?;
        args.get(at + 1).map(String::as_str)
    };
    let result = match args.first().map(String::as_str) {
        Some("version") => manifest::read_version("Cargo.toml").map(|version| {
            println!("{version}");
            true
        }),
        Some("version-check") => version_check::run(flag("--pr-manifest"), flag("--report-file")),
        Some("release-guard") => match flag("--since") {
            Some(since) => release_guard::run(since, flag("--until").unwrap_or("HEAD")),
            None => Err("--since <sha> is required.".into()),
        },
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("[ERROR] {message}");
            ExitCode::FAILURE
        }
    }
}

fn output_of(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("Could not run {program}: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}
