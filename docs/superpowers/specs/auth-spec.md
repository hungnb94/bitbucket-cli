# Auth Feature — Spec

**Last updated:** 2026-12-23  
**Status:** Implemented  
**Branch:** w2/feature/auth

---

## Overview

Authentication module for the Bitbucket CLI. Supports login via Atlassian API token (App Passwords deprecated and removed July 28, 2026), logout, and `whoami`. Credentials stored in a local JSON file with environment variable override for CI use.

Auth uses **HTTP Basic Auth** (`email:apiToken` base64-encoded) for all API calls — both credential validation (`/user` endpoint) and the general HTTP client.

---

## Commands

```
bitbucket auth login [--email <email> --token <token>] [-y]   # validate token, save config
bitbucket auth logout [-y]                                     # prompts confirmation, deletes config
bitbucket auth whoami                                          # prints current user info from Bitbucket API
```

---

## Data Model

```rust
// crates/bitbucket/src/shell/config.rs
pub struct Credentials { pub email: String, pub api_token: String }

pub enum AuthState {
    Environment(Credentials),
    File(Credentials),
    LoggedOut,
}
```

---

## Config Storage

File: `~/.config/bitbucket-cli/config.json` (permissions: `600`)

```json
{
  "email": "user@example.com",
  "apiToken": "xxxxxxxxxxxx"
}
```

Environment variable override (takes precedence over config file, for CI):
- `BITBUCKET_EMAIL`
- `BITBUCKET_API_TOKEN`

---

## Project Structure

- `crates/bitbucket/src/commands/auth.rs`: login, logout, whoami, and `require_login()` for other commands
- `crates/bitbucket/src/shell/config.rs`: `AuthState::load()`, `save()`, `remove()`
- `crates/bitbucket/src/shell/api.rs`: `fetch_account()` calls `GET /user`
- `crates/bitbucket/src/shell/http.rs`: adds the Basic Auth header to every request

---

## Auth State

`AuthState::load()` is the single source of truth for credential resolution:

- `Environment` if both `BITBUCKET_EMAIL` and `BITBUCKET_API_TOKEN` are set.
- `File` if the config file has both values.
- `LoggedOut` otherwise.

---

## Login Flow

```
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
     ✓ Pull requests: Read       (to list/view PRs, post comments)
     ✓ Pull requests: Write      (to approve/decline/merge PRs)

   Optional scopes:
     • Repositories: Write       (if you want to create PRs later)
     • Pipelines: Read           (if you want to view CI/CD)

? Email: user@example.com
? API token: **********************

  Verifying credentials...
✓ Verified — welcome John Doe
✓ Credentials saved to ~/.config/bitbucket-cli/config.json
```

**Options:**

| Flag | Description |
|---|---|
| `--email <email>` | Email address (non-interactive; must be used with `--token`) |
| `--token <token>` | API token (non-interactive; must be used with `--email`) |
| `-y, --yes` | Overwrite existing credentials without prompting |

**Non-interactive login:**

```
$ bitbucket auth login --email user@example.com --token <api-token>

  Verifying credentials...
✓ Verified — welcome John Doe
✓ Credentials saved to ~/.config/bitbucket-cli/config.json
```

### Login edge cases

**Decision tree:**

```
auth login
  ├── Environment → error + exit(1)
  ├── File → no --yes: confirm re-authenticate → no: exit / yes: login flow
  │                     → with --yes: skip confirm, proceed to login flow
  └── LoggedOut → login flow
        ├── --email + --token both set → skip guide + prompts, validate immediately
        ├── only one of --email/--token set → error + exit(1)
        └── neither set → login guide, interactive prompts
```

- **Env vars set:** `✗ Credentials are set via environment variables (BITBUCKET_EMAIL, BITBUCKET_API_TOKEN). Unset them to use auth login.`
- **Already logged in:** `Already logged in as <email>. Re-authenticate?` (default: false) — if yes, runs full login flow.
- **Only one of `--email`/`--token`:** `✗ --email and --token must be used together` + `exit(1)`.
- **Verification failure:** spinner fails, prints error message + hint to re-run `auth login`, then `exit(1)`.

---

## Logout Flow

```
$ bitbucket auth logout

? Remove saved credentials? (y/N) y
✓ Removed ~/.config/bitbucket-cli/config.json
```

**Options:**

| Flag | Description |
|---|---|
| `-y, --yes` | Skip the "Remove saved credentials?" confirmation prompt |

Non-interactive: `bitbucket auth logout --yes`

### Logout edge cases

**Decision tree:**

```
auth logout
  ├── LoggedOut → error + exit(1)
  ├── Environment → error + exit(1)
  └── File → confirm + remove file
```

- **Not logged in:** `✗ Not logged in.`
- **Env vars set:** `✗ Credentials are set via environment variables. Unset BITBUCKET_EMAIL and BITBUCKET_API_TOKEN from your shell to log out.`

Environment variables cannot be cleared programmatically — a child process cannot write back to the parent shell environment — so the correct behavior is to block and instruct the user.

---

## Whoami

```
$ bitbucket auth whoami

  Username:     johndoe
  Display name: John Doe
  Account ID:   557058:xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx
```

If not logged in:
```
✗ Not logged in. Run: bitbucket auth login
```

---

## Error Handling

| Scenario | Behavior |
|----------|----------|
| 401 Unauthorized | Spinner fails with `401 Unauthorized`, prompts to re-run `auth login` |
| 403 Forbidden | `403 Forbidden: token missing required scopes, check your token scopes` |
| Network timeout | Retry once automatically, then fail with `Connection failed after retry.` |
| Config not found | Prompt to run `auth login` |
| Env vars block login | Error + `exit(1)`, no prompt shown |
| Env vars block logout | Error + `exit(1)`, no prompt shown |

---

## Security

- API token stored plain text in user config directory (same approach as `gh` CLI)
- Config file permissions set to `600` on creation
- Never log token to stdout/stderr
- Env var credentials never written to config file

---

## Tests

- `crates/contract/tests/auth.rs`: every auth command against a fake Bitbucket, the 1.x config file, file mode 600, error messages
- `crates/contract/tests/terminal.rs`: prompts, the hidden token, and Ctrl+C in a pseudo-terminal
- `crates/contract/tests/timeouts.rs`: one retry after a timeout
