use inquire::{Confirm, InquireError, Password, PasswordDisplayMode, Text};
use std::io::{BufRead, IsTerminal, Write};

#[derive(Debug, PartialEq)]
pub enum Stopped {
    Interrupted,
    EndOfInput,
}

pub fn confirm(question: &str) -> Result<bool, Stopped> {
    if !std::io::stdin().is_terminal() {
        return Ok(is_yes(&read_piped_line(question)?));
    }
    Confirm::new(question)
        .with_default(false)
        .with_parser(&|answer| Ok(is_yes(answer)))
        .prompt()
        .map_err(stopped)
}

pub fn text(label: &str) -> Result<String, Stopped> {
    if !std::io::stdin().is_terminal() {
        return read_piped_line(label);
    }
    Text::new(label).prompt().map_err(stopped)
}

pub fn password(label: &str) -> Result<String, Stopped> {
    if !std::io::stdin().is_terminal() {
        return read_piped_line(label);
    }
    Password::new(label)
        .with_display_mode(PasswordDisplayMode::Masked)
        .without_confirmation()
        .prompt()
        .map_err(stopped)
}

fn is_yes(answer: &str) -> bool {
    answer.trim_start().to_lowercase().starts_with('y')
}

fn read_piped_line(question: &str) -> Result<String, Stopped> {
    let mut stderr = std::io::stderr();
    let _ = write!(stderr, "? {question} ");
    let mut line = String::new();
    let read = std::io::stdin().lock().read_line(&mut line);
    let _ = writeln!(stderr);
    match read {
        Ok(0) | Err(_) => Err(Stopped::EndOfInput),
        Ok(_) => Ok(line.trim_end_matches(['\r', '\n']).to_owned()),
    }
}

fn stopped(error: InquireError) -> Stopped {
    match error {
        InquireError::OperationInterrupted | InquireError::OperationCanceled => {
            Stopped::Interrupted
        }
        _ => Stopped::EndOfInput,
    }
}
