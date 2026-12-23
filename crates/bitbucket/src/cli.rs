use clap::{Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "bitbucket",
    about = "Bitbucket CLI tool",
    version,
    args_override_self = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Manage Bitbucket authentication
    #[command(subcommand)]
    Auth(AuthCommand),
}

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Log in with your Atlassian email and API token
    Login(LoginArgs),
    /// Remove saved credentials
    Logout(LogoutArgs),
    /// Show current authenticated user
    Whoami,
}

#[derive(Debug, Args)]
pub struct LoginArgs {
    /// Email (non-interactive)
    #[arg(long, allow_hyphen_values = true)]
    pub email: Option<String>,
    /// API token (non-interactive)
    #[arg(long, allow_hyphen_values = true)]
    pub token: Option<String>,
    /// Skip confirmation when already logged in
    #[arg(short, long)]
    pub yes: bool,
}

#[derive(Debug, Args)]
pub struct LogoutArgs {
    /// Skip confirmation prompt
    #[arg(short, long)]
    pub yes: bool,
}
