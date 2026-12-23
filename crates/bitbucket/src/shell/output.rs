use crate::core::style::Style;
use indicatif::{ProgressBar, ProgressStyle};
use std::io::{IsTerminal, Write};
use std::time::Duration;

/// A process exit code for a command that already told the user why it stopped.
#[derive(Debug, PartialEq)]
pub struct Exit(pub u8);

pub fn stdout_style() -> Style {
    style_for(std::io::stdout().is_terminal())
}

fn stderr_style() -> Style {
    style_for(std::io::stderr().is_terminal())
}

fn style_for(is_terminal: bool) -> Style {
    let is_set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    let forced = std::env::var("FORCE_COLOR").ok();
    let colored = match forced.as_deref() {
        Some("0" | "false") => false,
        Some(_) => true,
        None => {
            is_terminal && !is_set("NO_COLOR") && std::env::var("TERM").as_deref() != Ok("dumb")
        }
    };
    Style { colored }
}

/// Writes a line to stdout and ignores a closed pipe, as in `bitbucket pr diff 1 | head`.
pub fn print(text: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{text}");
}

fn print_status(text: &str) {
    let _ = writeln!(std::io::stderr().lock(), "{text}");
}

pub fn print_done(text: &str) {
    print(&format!("{} {text}", stdout_style().green("✓")));
}

pub fn refuse(message: &str) -> Exit {
    print_status(&format!("{} {message}", stderr_style().red("✗")));
    Exit(1)
}

pub fn succeed(message: &str) {
    print_status(&format!("{} {message}", stderr_style().green("✔")));
}

pub fn fail(message: &str) -> Exit {
    print_status(&format!("{} {message}", stderr_style().red("✖")));
    Exit(1)
}

/// Runs `work` while a spinner shows `message` on stderr.
pub fn with_spinner<T>(message: &str, work: impl FnOnce() -> T) -> T {
    if !std::io::stderr().is_terminal() {
        print_status(&format!("- {message}"));
        return work();
    }
    let spinner = ProgressBar::new_spinner()
        .with_style(ProgressStyle::default_spinner())
        .with_message(message.to_owned());
    spinner.enable_steady_tick(Duration::from_millis(80));
    let result = work();
    spinner.finish_and_clear();
    result
}
