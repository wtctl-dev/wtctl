#!/bin/sh
# Installs wtctl on Linux and macOS, or upgrades it:
#
#   curl -fsSL https://wtctl.dev/install.sh | sh
#
# Two variables change what it does:
#
#   WTCTL_VERSION      the release to install, such as v0.1.0, in place of the newest
#   WTCTL_INSTALL_DIR  the folder for the binary, in place of ~/.local/bin

set -eu

RELEASES=https://github.com/wtctl-dev/wtctl/releases

main() {
  archive="wtctl-$(target).tar.gz"
  if [ -n "${WTCTL_VERSION:-}" ]; then
    source="$RELEASES/download/v${WTCTL_VERSION#v}"
  else
    source="$RELEASES/latest/download"
  fi

  folder="${WTCTL_INSTALL_DIR:-${HOME:?is not set}/.local/bin}"
  mkdir -p "$folder"
  # With `CDPATH`, `cd` would print the folder as well.
  folder="$(CDPATH='' cd -- "$folder" && pwd)"
  wtctl="$folder/wtctl"
  [ ! -d "$wtctl" ] || fail "$wtctl is a folder; name another one with WTCTL_INSTALL_DIR"

  # In the same folder, putting the binary in its place is a rename, which is
  # done as a whole or not at all.
  temporary="$(mktemp -d "$folder/.wtctl-install.XXXXXX")"
  trap 'rm -rf "$temporary"' EXIT
  trap 'exit 129' HUP
  trap 'exit 130' INT
  trap 'exit 141' PIPE
  trap 'exit 143' TERM

  echo "Downloading $source/$archive"
  download "$source/$archive" "$temporary/$archive"
  download "$source/SHA256SUMS" "$temporary/SHA256SUMS"
  check "$archive"
  (cd "$temporary" && tar -xzof "$archive") || fail "cannot unpack $archive"
  new="$temporary/wtctl"
  version="$("$new" --version)" || fail "the new wtctl does not run on this machine; nothing was changed"

  # Stopping between here and the start of the new server would leave the machine
  # without one. So nothing is printed either, because the terminal can be gone.
  trap '' HUP INT TERM
  # The new wtctl can stop a server of any version.
  stopped="$("$new" server stop --json)" || {
    reason="$(echo "$stopped" | sed 's/.*"message":"\(.*\)".*/\1/')"
    fail "the running server cannot be stopped, so wtctl was not replaced: $reason"
  }
  case "$stopped" in
    *'"stopped":true'*) had_server=true ;;
    *) had_server=false ;;
  esac
  if mv -f "$new" "$wtctl"; then is_replaced=true; else is_replaced=false; fi
  is_started=true
  if $had_server; then
    started="$("$wtctl" server start 2>&1)" || is_started=false
  fi

  $is_replaced || fail "cannot replace $wtctl"
  echo "Installed $version as $wtctl"
  if $had_server && $is_started; then echo "$started"; fi
  say_what_is_left
  $is_started || fail "wtctl is installed, but its server did not start again. If you run a command that is named here, run it with $wtctl:
$started"
}

# The name that the release has for this system.
target() {
  system="$(uname -s)"
  processor="$(uname -m)"
  # A shell that runs under Rosetta is told that the processor is one of Intel.
  if [ "$system" = Darwin ] && [ "$(sysctl -n sysctl.proc_translated 2>/dev/null)" = 1 ]; then
    processor=arm64
  fi
  case "$system $processor" in
    'Linux x86_64') echo x86_64-unknown-linux-musl ;;
    'Linux aarch64' | 'Linux arm64') echo aarch64-unknown-linux-musl ;;
    'Darwin x86_64') echo x86_64-apple-darwin ;;
    'Darwin arm64') echo aarch64-apple-darwin ;;
    *) fail "there is no wtctl for $system on $processor; to build it from source, see https://github.com/wtctl-dev/wtctl#building-from-source" ;;
  esac
}

download() {
  curl --fail --silent --show-error --location --proto '=https' --retry 3 --output "$2" "$1" ||
    fail "cannot download $1"
}

# Compares the file with its checksum in the release.
check() {
  expected="$(awk -v name="$1" '$2 == name { print $1 }' "$temporary/SHA256SUMS")"
  if command -v sha256sum >/dev/null; then
    actual="$(sha256sum <"$temporary/$1")"
  else
    actual="$(shasum -a 256 <"$temporary/$1")"
  fi
  if [ -z "$expected" ] || [ "${actual%% *}" != "$expected" ]; then
    fail "the checksum of $1 is not that of the release, so the download may be damaged; nothing was changed"
  fi
}

say_what_is_left() {
  case ":$PATH:" in
    *":$folder:"*)
      first="$(command -v wtctl || true)"
      if [ "$first" != "$wtctl" ]; then
        echo
        echo "Another wtctl comes first on your PATH: $first"
      fi
      ;;
    *)
      echo
      echo "$folder is not on your PATH. To add it, run this, and open a new terminal:"
      case "${SHELL:-}" in
        */fish) echo "  fish_add_path '$folder'" ;;
        */zsh) echo "  echo 'export PATH=\"$folder:\$PATH\"' >> ~/.zshrc" ;;
        */bash) echo "  echo 'export PATH=\"$folder:\$PATH\"' >> ~/$(bash_settings)" ;;
        *) echo "  echo 'export PATH=\"$folder:\$PATH\"' >> ~/.profile" ;;
      esac
      ;;
  esac
  if ! $had_server; then
    echo
    echo 'Next, start the server of wtctl:'
    echo '  wtctl server start           # until the machine restarts'
    echo '  wtctl server auto-start on   # now, and each time you log in'
  fi
}

# The terminal of macOS starts each bash as a login shell.
bash_settings() {
  if [ "$(uname -s)" = Darwin ]; then echo .bash_profile; else echo .bashrc; fi
}

fail() {
  echo "error: $1" >&2
  exit 1
}

# The script itself comes through standard input. Nothing runs before this line, so
# one that was cut off does nothing.
main </dev/null
