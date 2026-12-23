---
name: bitbucket-cli
description: >
  Complete guide for using the bitbucket CLI (hungnb94/bitbucket-cli) to manage Bitbucket pull requests from the terminal.
  Use this skill whenever the user asks about: creating PRs, listing/viewing/approving/declining/merging PRs,
  updating PRs (title, description), posting comments, diffing changes,
  authenticating with Bitbucket, or any `bitbucket` CLI command.
  Trigger on phrases like: "create a PR", "list PRs", "approve PR", "view diff", "comment on PR",
  "decline PR", "update PR", "change PR title", "bitbucket login", "bitbucket auth",
  "bitbucket pull request", "bitbucket cli".
  Make sure to use this skill whenever the user mentions Bitbucket and terminal/CLI/command line,
  even if they don't explicitly ask for the bitbucket-cli tool.
---

# bitbucket CLI

A CLI tool to manage Bitbucket pull requests from the terminal. One binary for macOS and Linux; it does not need Node.js.

## Install or update

```bash
curl -fsSL https://raw.githubusercontent.com/hungnb94/bitbucket-cli/main/install.sh | bash
```

Open a new terminal afterwards. In a shell that does not read the startup file, call `~/.bitbucket-cli/bin/bitbucket`.

If `bitbucket --version` still prints 1.x, an older npm copy comes first in the `PATH`: `npm uninstall -g @hungnb94/bitbucket-cli`.

## Authentication

### Login (interactive)
```bash
bitbucket auth login
# prompts for email + API token
```

### Login (non-interactive)
```bash
bitbucket auth login --email user@example.com --token <api-token>
```

Get an API token at https://id.atlassian.com/manage-profile/security/api-tokens  
Required scopes: **User: Read**, **Repositories: Read**, **Pull requests: Read**, **Pull requests: Write**

### Other auth commands
```bash
bitbucket auth whoami   # show current logged-in user
bitbucket auth logout   # remove saved credentials
bitbucket auth logout --yes  # skip confirmation
```

### CI / environment variables
```bash
BITBUCKET_EMAIL=user@example.com
BITBUCKET_API_TOKEN=your-token
```
Env vars take precedence over `~/.config/bitbucket-cli/config.json`.

---

## Pull Requests

All `pr` commands auto-detect workspace and repo from the current directory's git remote.  
Override with `--workspace <ws>` and `--repo <repo>` if needed.

### List PRs
```bash
bitbucket pr list                    # open PRs (default)
bitbucket pr list --state merged     # merged | declined | all
bitbucket pr list --limit 50         # default: 20
```

### View PR details
```bash
bitbucket pr view 42
# shows title, state, author, reviewers, who approved, changed files
```

### Diff
```bash
bitbucket pr diff 42
```

### Approve
```bash
bitbucket pr approve 42        # prompts for confirmation
bitbucket pr approve 42 --yes  # skip prompt
```

### Decline
```bash
bitbucket pr decline 42
bitbucket pr decline 42 --yes
```

### Comment
```bash
bitbucket pr comment 42 "Looks good!"
bitbucket pr comment 42 "Fix this" --file src/foo.ts --line 10
# --file and --line must be used together for inline comments
```

### Create PR
```bash
bitbucket pr create --title "feat: add login page"

# Full options:
bitbucket pr create \
  --title "feat: add login page" \
  --source feature/login \
  --target develop \
  --description "Adds the login page with JWT auth" \
  --default-reviewers \
  --reviewer "{a1b2c3d4-e5f6-7890-abcd-ef1234567890}" \
  --yes
```

Options:
- `--title` (required)
- `--source` — source branch (default: current branch)
- `--target` — target branch (default: auto-detected `main` or `master`)
- `--description` — PR description
- `--reviewer <id>` — add a reviewer by uuid (`{...}`) or account_id; repeat the flag for more
- `--default-reviewers` — add the repository's effective default reviewers; the author is left out automatically
- `-y, --yes` — skip confirmation prompt

### Update PR
```bash
bitbucket pr update 42                          # show current title + description (no flags = read-only)
bitbucket pr update 42 --title "New title" --yes
bitbucket pr update 42 --description "Updated description" --yes
bitbucket pr update 42 --default-reviewers --yes   # add default reviewers, keep existing ones
```

Options:
- `--title <text>` — update PR title (cannot be empty)
- `--description <text>` — update PR description
- `--reviewer <id>` — add a reviewer (repeatable); existing reviewers are kept
- `--default-reviewers` — add the repository's default reviewers; existing reviewers are kept
- `-y, --yes` — skip confirmation prompt

Reviewer IDs must be a uuid or an account_id, not a display name. Bitbucket does not add default reviewers to PRs created through the API, so pass `--default-reviewers` when you want them.

Without any flags the command fetches the PR and prints the current title and description — useful for a quick read-only look before making changes.

---

## Tips

- Use `--yes` / `-y` on all commands to run non-interactively (useful in scripts/CI).
- The CLI reads git remote to detect workspace and repo automatically — run commands from inside the repo.
- Credentials are stored at `~/.config/bitbucket-cli/config.json` with `600` permissions.
