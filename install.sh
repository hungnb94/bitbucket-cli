#!/usr/bin/env bash
# Installs or updates the bitbucket CLI in ~/.bitbucket-cli/bin.
#
#   curl -fsSL https://raw.githubusercontent.com/hungnb94/bitbucket-cli/main/install.sh | bash
#
# Set PROFILE to the shell startup file to edit, or to /dev/null to edit none.

RELEASES_URL="${BITBUCKET_RELEASES_URL:-https://github.com/hungnb94/bitbucket-cli/releases}"
BIN_DIR="$HOME/.bitbucket-cli/bin"
# shellcheck disable=SC2016 # the shell startup file must expand these
PATH_LINE='export PATH="$HOME/.bitbucket-cli/bin:$PATH" # bitbucket-cli'
NPM_PACKAGE='@hungnb94/bitbucket-cli'

say() {
  printf '=> %s\n' "$*"
}

die() {
  printf 'Error: %s\n' "$*" >&2
  exit 1
}

detect_target() {
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"
  if [ "$os" = Darwin ] && [ "$arch" = x86_64 ] &&
    [ "$(sysctl -n sysctl.proc_translated 2>/dev/null)" = 1 ]; then
    arch=arm64
  fi
  case "$os/$arch" in
    Darwin/arm64) echo aarch64-apple-darwin ;;
    Darwin/x86_64) echo x86_64-apple-darwin ;;
    Linux/aarch64 | Linux/arm64) echo aarch64-unknown-linux-musl ;;
    Linux/x86_64 | Linux/amd64) echo x86_64-unknown-linux-musl ;;
    *) die "there is no bitbucket binary for $os $arch. Supported: macOS and Linux on x64 or ARM64." ;;
  esac
}

latest_version() {
  local url
  url="$(curl -fsSL -o /dev/null -w '%{url_effective}' "$RELEASES_URL/latest")" ||
    die "could not reach $RELEASES_URL. Check your network connection and try again."
  case "$url" in
    */tag/*) echo "${url##*/tag/}" ;;
    *) die "there is no published release at $RELEASES_URL." ;;
  esac
}

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1"
  else
    shasum -a 256 "$1"
  fi | cut -d ' ' -f 1
}

download() {
  curl -fsSL -o "$2" "$RELEASES_URL/download/$1" ||
    die "could not download $1. If this release is new, its files may still be uploading: try again in a few minutes."
}

install_binary() {
  local version="$1" asset="bitbucket-$2" expected
  download "$version/$asset" "$DOWNLOAD_DIR/bitbucket"
  download "$version/SHA256SUMS" "$DOWNLOAD_DIR/SHA256SUMS"
  expected="$(awk -v name="$asset" '$2 == name { print $1 }' "$DOWNLOAD_DIR/SHA256SUMS")"
  [ -n "$expected" ] || die "SHA256SUMS has no entry for $asset. Nothing was installed."
  [ "$(sha256_of "$DOWNLOAD_DIR/bitbucket")" = "$expected" ] ||
    die "the checksum of $asset does not match. Nothing was installed."
  chmod 755 "$DOWNLOAD_DIR/bitbucket"
  "$DOWNLOAD_DIR/bitbucket" --version >/dev/null ||
    die "the downloaded binary does not run on this machine. Nothing was installed."
  mv -f "$DOWNLOAD_DIR/bitbucket" "$BIN_DIR/bitbucket"
}

detect_profile() {
  if [ -n "${PROFILE:-}" ]; then
    echo "$PROFILE"
    return
  fi
  case "${SHELL:-}" in
    */zsh) echo "${ZDOTDIR:-$HOME}/.zshrc" ;;
    */bash)
      if [ "$(uname -s)" = Darwin ]; then
        echo "$HOME/.bash_profile"
      else
        echo "$HOME/.bashrc"
      fi
      ;;
  esac
}

add_to_path() {
  local profile
  profile="$(detect_profile)"
  if [ "$profile" = /dev/null ]; then
    say "PROFILE is /dev/null, so no startup file was changed. Add this line yourself:"
    printf '\n   %s\n\n' "$PATH_LINE"
  elif [ -z "$profile" ]; then
    say "Your shell is not zsh or bash. Add $BIN_DIR to the front of its PATH."
  elif grep -qsF "$PATH_LINE" "$profile"; then
    say "$profile already sets the PATH"
  elif printf '\n%s\n' "$PATH_LINE" 2>/dev/null >>"$profile"; then
    say "Added $BIN_DIR to the PATH in $profile"
  else
    say "Could not write $profile. Add this line yourself:"
    printf '\n   %s\n\n' "$PATH_LINE"
  fi
}

warn_about_npm_copies() {
  local copy
  { type -aP bitbucket 2>/dev/null || true; } | sort -u | while IFS= read -r copy; do
    case "$(readlink "$copy")" in
      *"$NPM_PACKAGE"*)
        say "An older npm copy is still at $copy. Remove it with:"
        printf '\n   npm uninstall -g --prefix "%s" %s\n\n' "$(dirname "$(dirname "$copy")")" "$NPM_PACKAGE"
        ;;
    esac
  done
}

main() {
  set -euo pipefail
  local target version
  command -v curl >/dev/null 2>&1 || die "curl is required."
  target="$(detect_target)"
  version="$(latest_version)"
  say "Installing bitbucket $version for $target"
  mkdir -p "$BIN_DIR" || die "could not create $BIN_DIR."
  DOWNLOAD_DIR="$(mktemp -d "$BIN_DIR/.download.XXXXXX")"
  trap 'rm -rf "$DOWNLOAD_DIR"' EXIT
  install_binary "$version" "$target"
  say "Installed $BIN_DIR/bitbucket"
  add_to_path
  warn_about_npm_copies
  say "Open a new terminal, then run: bitbucket auth login"
}

main "$@"
