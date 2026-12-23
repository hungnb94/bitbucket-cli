mod cli;
mod commands;
#[allow(dead_code)]
mod core;
#[allow(dead_code)]
mod shell;

use clap::Parser;
use cli::{Cli, Command};
use shell::output::Exit;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            let _ = error.print();
            return ExitCode::from(u8::from(error.use_stderr()));
        }
    };
    let result = match cli.command {
        Command::Auth(command) => commands::auth::run(command),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(Exit(code)) => ExitCode::from(code),
    }
}
