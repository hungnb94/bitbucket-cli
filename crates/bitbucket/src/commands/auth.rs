use crate::cli::{AuthCommand, LoginArgs, LogoutArgs};
use crate::shell::api::fetch_account;
use crate::shell::config::{self, AuthState, Credentials};
use crate::shell::output::{
    Exit, fail, print, print_done, refuse, stdout_style, succeed, with_spinner,
};
use crate::shell::prompt::{self, Stopped};

pub fn run(command: AuthCommand) -> Result<(), Exit> {
    match command {
        AuthCommand::Login(args) => login(args),
        AuthCommand::Logout(args) => logout(args),
        AuthCommand::Whoami => whoami(),
    }
}

pub fn require_login() -> Result<Credentials, Exit> {
    load_state()?.into_credentials().ok_or_else(|| {
        let command = stdout_style().cyan("bitbucket auth login");
        refuse(&format!("Not logged in. Run: {command}"))
    })
}

fn load_state() -> Result<AuthState, Exit> {
    AuthState::load().map_err(|message| refuse(&message))
}

fn login(args: LoginArgs) -> Result<(), Exit> {
    match load_state()? {
        AuthState::Environment(_) => {
            return Err(refuse(
                "Credentials are set via environment variables (BITBUCKET_EMAIL, BITBUCKET_API_TOKEN). Unset them to use auth login.",
            ));
        }
        AuthState::File(saved) if !args.yes => {
            let question = format!("Already logged in as {}. Re-authenticate?", saved.email);
            if !prompt::confirm(&question).map_err(exit_for)? {
                return Ok(());
            }
        }
        _ => {}
    }
    let credentials = read_credentials(args)?;
    match with_spinner("Verifying credentials...", || verify_and_save(&credentials)) {
        Ok(name) => {
            succeed(&format!("Verified — welcome {name}"));
            print_done(&format!(
                "Credentials saved to {}",
                config::path().display()
            ));
            Ok(())
        }
        Err(message) => {
            let exit = fail(&format!("Verification failed — {message}"));
            let command = stdout_style().cyan("bitbucket auth login");
            print(&format!(
                "  Check your email and API token, then run {command}"
            ));
            Err(exit)
        }
    }
}

fn read_credentials(args: LoginArgs) -> Result<Credentials, Exit> {
    let given = |flag: Option<String>| flag.filter(|value| !value.is_empty());
    match (given(args.email), given(args.token)) {
        (Some(email), Some(api_token)) => Ok(Credentials { email, api_token }),
        (None, None) => {
            print_login_guide();
            let email = prompt::text("Email:").map_err(exit_for)?.trim().to_owned();
            let api_token = prompt::password("API token:").map_err(exit_for)?;
            Ok(Credentials { email, api_token })
        }
        _ => Err(refuse("--email and --token must be used together")),
    }
}

fn verify_and_save(credentials: &Credentials) -> Result<String, String> {
    let account = fetch_account(credentials)?;
    config::save(credentials)?;
    Ok(or_undefined(account.display_name))
}

fn logout(args: LogoutArgs) -> Result<(), Exit> {
    match load_state()? {
        AuthState::LoggedOut => return Err(refuse("Not logged in.")),
        AuthState::Environment(_) => {
            return Err(refuse(
                "Credentials are set via environment variables. Unset BITBUCKET_EMAIL and BITBUCKET_API_TOKEN from your shell to log out.",
            ));
        }
        AuthState::File(_) => {}
    }
    if !args.yes && !prompt::confirm("Remove saved credentials?").map_err(exit_for)? {
        return Ok(());
    }
    config::remove().map_err(|message| refuse(&message))?;
    print_done(&format!("Removed {}", config::path().display()));
    Ok(())
}

fn whoami() -> Result<(), Exit> {
    let credentials = require_login()?;
    let account = with_spinner("Fetching user info...", || fetch_account(&credentials))
        .map_err(|message| fail(&format!("Failed to fetch user info: {message}")))?;
    print(&format!(
        "\n  Username:     {}\n  Display name: {}\n  Account ID:   {}",
        or_undefined(account.username),
        or_undefined(account.display_name),
        or_undefined(account.account_id),
    ));
    Ok(())
}

fn or_undefined(value: Option<String>) -> String {
    value.unwrap_or_else(|| "undefined".into())
}

fn exit_for(stopped: Stopped) -> Exit {
    match stopped {
        Stopped::Interrupted => Exit(1),
        Stopped::EndOfInput => Exit(0),
    }
}

fn print_login_guide() {
    let style = stdout_style();
    let info = style.blue("ℹ");
    let link = style.cyan("https://id.atlassian.com/manage-profile/security/api-tokens");
    let check = style.green("✓");
    print(&format!(
        "{info}  You need to create an API token on Atlassian before continuing.

   Visit: {link}

   Steps to create a token:
     1. Select \"Create API token with scopes\"
     2. Set a name and expiration date
     3. Select application: Bitbucket
     4. Select scopes as guided below
     5. Copy the token immediately — it is only shown once

   Minimum required scopes:
     {check} User: Read                (to fetch account info)
     {check} Repositories: Read        (to read repos, view diffs)
     {check} Pull requests: Read       (to list/view PRs, post comments)
     {check} Pull requests: Write      (to approve/decline/merge PRs)

   Optional scopes:
     • Repositories: Write       (if you want to create PRs later)
     • Pipelines: Read           (if you want to view CI/CD)
"
    ));
}
