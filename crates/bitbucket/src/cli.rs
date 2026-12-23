use clap::{Args, Parser, Subcommand, ValueEnum};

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
    /// Manage pull requests
    Pr(PrArgs),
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

#[derive(Debug, Args)]
pub struct PrArgs {
    #[command(flatten)]
    pub repository: RepositoryArgs,
    #[command(subcommand)]
    pub command: PrCommand,
}

#[derive(Debug, Args)]
pub struct RepositoryArgs {
    /// Bitbucket workspace
    #[arg(long, global = true, allow_hyphen_values = true)]
    pub workspace: Option<String>,
    /// Bitbucket repository slug
    #[arg(long, global = true, allow_hyphen_values = true)]
    pub repo: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum PrCommand {
    /// List pull requests
    List(ListArgs),
    /// View a pull request
    View(IdArgs),
    /// Show diff for a pull request
    Diff(IdArgs),
    /// Approve a pull request
    Approve(ConfirmedIdArgs),
    /// Decline a pull request
    Decline(ConfirmedIdArgs),
    /// Post a comment on a pull request
    Comment(CommentArgs),
    /// Create a pull request
    Create(CreateArgs),
    /// Update a pull request
    Update(UpdateArgs),
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum StateFilter {
    Open,
    Merged,
    Declined,
    All,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// Filter by state
    #[arg(long, value_enum, default_value = "open")]
    pub state: StateFilter,
    /// Number of PRs to show
    #[arg(
        long,
        value_name = "N",
        default_value = "20",
        allow_hyphen_values = true
    )]
    pub limit: String,
}

#[derive(Debug, Args)]
pub struct IdArgs {
    /// PR ID
    #[arg(allow_negative_numbers = true)]
    pub id: String,
}

#[derive(Debug, Args)]
pub struct ConfirmedIdArgs {
    #[command(flatten)]
    pub pr: IdArgs,
    /// Skip confirmation prompt
    #[arg(short, long)]
    pub yes: bool,
}

#[derive(Debug, Args)]
pub struct CommentArgs {
    #[command(flatten)]
    pub pr: IdArgs,
    /// Comment message
    pub message: String,
    /// File path for inline comment
    #[arg(long, value_name = "PATH", allow_hyphen_values = true)]
    pub file: Option<String>,
    /// Line number for inline comment
    #[arg(long, value_name = "N", allow_hyphen_values = true)]
    pub line: Option<String>,
}

#[derive(Debug, Args)]
pub struct ReviewerArgs {
    /// Add a reviewer by uuid or account_id (repeatable)
    #[arg(long, value_name = "ID", allow_hyphen_values = true)]
    pub reviewer: Vec<String>,
    /// Add the repository's default reviewers
    #[arg(long)]
    pub default_reviewers: bool,
}

impl ReviewerArgs {
    pub fn is_empty(&self) -> bool {
        self.reviewer.is_empty() && !self.default_reviewers
    }
}

#[derive(Debug, Args)]
pub struct CreateArgs {
    /// PR title
    #[arg(long, allow_hyphen_values = true)]
    pub title: String,
    /// PR description
    #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// Target branch (default: main or master)
    #[arg(long, value_name = "BRANCH", allow_hyphen_values = true)]
    pub target: Option<String>,
    /// Source branch (default: current branch)
    #[arg(long, value_name = "BRANCH", allow_hyphen_values = true)]
    pub source: Option<String>,
    #[command(flatten)]
    pub reviewers: ReviewerArgs,
    /// Skip confirmation prompt
    #[arg(short, long)]
    pub yes: bool,
}

#[derive(Debug, Args)]
pub struct UpdateArgs {
    #[command(flatten)]
    pub pr: IdArgs,
    /// Update PR title
    #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
    pub title: Option<String>,
    /// Update PR description
    #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
    pub description: Option<String>,
    #[command(flatten)]
    pub reviewers: ReviewerArgs,
    /// Skip confirmation prompt
    #[arg(short, long)]
    pub yes: bool,
}
