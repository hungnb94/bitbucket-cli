# bitbucket-cli

Bitbucket CLI tool for managing pull requests from the terminal. A single binary for macOS and Linux, on x64 and ARM64.

[![Latest release](https://img.shields.io/github/v/release/hungnb94/bitbucket-cli.svg)](https://github.com/hungnb94/bitbucket-cli/releases/latest)

## Prerequisites

- An Atlassian API token — create one at https://id.atlassian.com/manage-profile/security/api-tokens

## Installation

### Install or update

```bash
curl -fsSL https://raw.githubusercontent.com/hungnb94/bitbucket-cli/main/install.sh | bash
```

The script downloads the latest release, checks its SHA-256 sum, and puts the binary in `~/.bitbucket-cli/bin`. It then adds that folder to the `PATH` in your zsh or bash startup file. Open a new terminal to use it. Run the same command again to update.

Set `PROFILE` to choose the startup file, or to `/dev/null` to change none:

```bash
curl -fsSL https://raw.githubusercontent.com/hungnb94/bitbucket-cli/main/install.sh | PROFILE=/dev/null bash
```

### Coming from npm

The npm package `@hungnb94/bitbucket-cli` stops at 1.3.0. Run the install command above, then remove the npm copy:

```bash
npm uninstall -g @hungnb94/bitbucket-cli
```

Commands, flags, and your saved login stay the same.

### Uninstall

```bash
rm -r ~/.bitbucket-cli
```

Then delete the line that ends with `# bitbucket-cli` from your shell startup file. Your login stays in `~/.config/bitbucket-cli`; run `bitbucket auth logout` first to remove it.

### From source

```bash
git clone https://github.com/hungnb94/bitbucket-cli.git
cd bitbucket-cli
cargo install --locked --path crates/bitbucket
```

## Authentication

### Login

```console
$ bitbucket auth login

ℹ  You need to create an API token on Atlassian before continuing.

   Visit: https://id.atlassian.com/manage-profile/security/api-tokens

   Steps to create a token:
     1. Select "Create API token with scopes"
     2. Set a name and expiration date
     3. Select application: Bitbucket
     4. Select scopes as guided below
     5. Copy the token immediately — it is only shown once

   Minimum required scopes:
     ✓ User: Read                (to fetch account info)
     ✓ Repositories: Read        (to read repos, view diffs)
     ✓ Pull requests: Read       (to list/view PRs)
     ✓ Pull requests: Write      (to approve/decline/merge PRs, post comments)

? Email: user@example.com
? API token: **********************

  Verifying credentials...
✓ Verified — welcome John Doe
✓ Credentials saved to ~/.config/bitbucket-cli/config.json
```

Non-interactive:

```console
$ bitbucket auth login --email user@example.com --token <api-token>

  Verifying credentials...
✓ Verified — welcome John Doe
✓ Credentials saved to ~/.config/bitbucket-cli/config.json
```

Options:
- `--email <email>` — Email address (non-interactive; must be used with `--token`)
- `--token <token>` — API token (non-interactive; must be used with `--email`)
- `-y, --yes` — Overwrite existing credentials without prompting

### Logout

```console
$ bitbucket auth logout

? Remove saved credentials? (y/N) y
✓ Removed ~/.config/bitbucket-cli/config.json
```

Options:
- `-y, --yes` — Skip confirmation prompt

### Whoami

```console
$ bitbucket auth whoami

  Username:     johndoe
  Display name: John Doe
  Account ID:   557058:xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx
```

## Pull Requests

All `pr` subcommands auto-detect the workspace and repository from the current directory's git remote.

### List

```console
$ bitbucket pr list
$ bitbucket pr list --state merged
$ bitbucket pr list --limit 50
```

Options:
- `--state <state>` — Filter by state: `open`, `merged`, `declined`, `all` (default: `open`)
- `--limit <n>` — Number of PRs to show (default: `20`)

### View

```console
$ bitbucket pr view 42
```

Shows PR details including title, state, author, reviewers, who approved, and changed files.
`Approved: (none)` means nobody approved yet; `(unknown)` means Bitbucket did not send the approvals.

### Diff

```console
$ bitbucket pr diff 42
```

### Approve

```console
$ bitbucket pr approve 42
$ bitbucket pr approve 42 --yes
```

Prompts for confirmation before approving. Use `-y, --yes` to skip the prompt (non-interactive).

### Decline

```console
$ bitbucket pr decline 42
$ bitbucket pr decline 42 --yes
```

Prompts for confirmation before declining. Use `-y, --yes` to skip the prompt (non-interactive).

### Comment

```console
$ bitbucket pr comment 42 "Looks good!"
$ bitbucket pr comment 42 "Fix this" --file src/foo.ts --line 10
```

Options:
- `--file <path>` — File path for an inline comment (must be used with `--line`)
- `--line <n>` — Line number for an inline comment (must be used with `--file`)

### Create

```console
$ bitbucket pr create --title "feat: add login page"
$ bitbucket pr create --title "feat: add login page" --source feature/login --target develop --yes
$ bitbucket pr create --title "feat: add login page" --default-reviewers --reviewer "{a1b2c3d4-e5f6-7890-abcd-ef1234567890}"
```

Prompts for confirmation showing title, source → target branch, description, and reviewers before creating. Use `-y, --yes` to skip the prompt (non-interactive).

Options:
- `--title <title>` — PR title (required)
- `--source <branch>` — Source branch (default: current branch)
- `--target <branch>` — Target branch (default: auto-detected `main` or `master`)
- `--description <text>` — PR description
- `--reviewer <id>` — Add a reviewer by uuid or account_id (repeatable)
- `--default-reviewers` — Add the repository's default reviewers (the PR author is left out)
- `-y, --yes` — Skip confirmation prompt

### Update

```console
$ bitbucket pr update 42
$ bitbucket pr update 42 --title "New title" --yes
$ bitbucket pr update 42 --description "Updated description" --yes
$ bitbucket pr update 42 --default-reviewers --yes
```

With no flags, prints current title and description. With flags, shows a change summary and prompts for confirmation before updating. Use `-y, --yes` to skip the prompt (non-interactive).

Options:
- `--title <text>` — Update PR title (cannot be empty)
- `--description <text>` — Update PR description
- `--reviewer <id>` — Add a reviewer by uuid or account_id (repeatable). Existing reviewers are kept.
- `--default-reviewers` — Add the repository's default reviewers. Existing reviewers are kept; the PR author is left out.
- `-y, --yes` — Skip confirmation prompt

## Agent Skill

### Install the skill

```bash
npx skills add hungnb94/bitbucket-cli --skill bitbucket-cli
```
or
```bash
npx skills add https://github.com/hungnb94/bitbucket-cli --skill bitbucket-cli
```

## Configuration

Credentials are saved to `~/.config/bitbucket-cli/config.json` with permissions `600`.

For CI environments, set environment variables to skip the config file:

```console
BITBUCKET_EMAIL=user@example.com
BITBUCKET_API_TOKEN=your-token
```

Environment variables take precedence over the config file.

## Development

| Folder | Content |
|---|---|
| `crates/bitbucket` | The CLI: pure logic in `core/`, I/O in `shell/`, commands in `commands/` |
| `crates/contract` | Tests that run the real binary against a fake Bitbucket, and tests for `install.sh` |
| `crates/xtask` | Release checks for CI, run with `cargo xtask` |

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Releasing

Every PR into `main` sets `version` under `[workspace.package]` in `Cargo.toml` itself. Run `cargo check` after that, and commit `Cargo.lock` too.

The bump follows the PR title (Conventional Commits): `feat` is minor, `fix`/`perf`/`refactor`/`revert` is patch, `!` or a `BREAKING CHANGE:` footer is major, and `docs`/`chore`/`ci`/`test`/`style`/`build` need no bump. Dependabot titles dependency updates `fix(deps)`, so bump the patch version on its branch before merging. Add the `skip-release` label to merge a releasing type without a release.

GitHub Actions checks this:

- **CI** runs lint and unit tests, then builds and tests the binary on macOS and Linux, on x64 and ARM64.
- **Version Check** checks that the PR title follows Conventional Commits and compares the PR's version with the latest release. The run summary shows the result and the suggested bump.
- **Release** runs on every push to `main`. When the `Cargo.toml` version is not released yet, it builds the four binaries, tags the commit, and publishes a GitHub Release once all files are attached. Run it by hand from the Actions tab to retry a failed release. It fails when a `feat`/`fix`/`perf`/`refactor`/`revert` change reached `main` after the current version was set, for example when two PRs bumped to the same version, and prints the bump to make in a follow-up PR.
