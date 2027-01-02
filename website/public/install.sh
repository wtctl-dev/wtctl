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
  version="${WTCTL_VERSION:-}"
  version="${version#v}"
  [ -n "$version" ] || version="$(newest)"
  source="$RELEASES/download/v$version"

  folder="${WTCTL_INSTALL_DIR:-${HOME:?is not set}/.local/bin}"
  mkdir -p "$folder"
  # With `CDPATH`, `cd` would print the folder as well.
  folder="$(CDPATH='' cd -- "$folder" && pwd)"
  wtctl="$folder/wtctl"
  [ ! -d "$wtctl" ] || fail "$wtctl is a folder; name another one with WTCTL_INSTALL_DIR"
  ! is_installed || already_installed

  # In the same folder, putting the binary in its place is a rename, which is
  # done as a whole or not at all.
  temporary="$(mktemp -d "$folder/.wtctl-install.XXXXXX")"
  lock="$folder/.wtctl-install.lock"
  has_lock=false
  trap 'rm -rf "$temporary"; unlock' EXIT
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
  "$new" --version >/dev/null || fail "the new wtctl does not run on this machine; nothing was changed"

  # Another run that stops and starts the server at the same moment could leave none.
  lock
  ! is_installed || already_installed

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
  echo "Installed wtctl $version as $wtctl"
  if $had_server && $is_started; then echo "$started"; fi
  say_how_to_find_it
  $had_server || say_how_to_start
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

# Where GitHub leads to is the address of the newest release, which ends with its version.
newest() {
  address="$(curl --silent --show-error --head --no-location --proto '=https' --retry 3 --output /dev/null \
    --write-out '%{redirect_url}' "$RELEASES/latest")" || fail "cannot reach $RELEASES/latest"
  case "$address" in
    */tag/v*) echo "${address##*/tag/v}" ;;
    *) fail "cannot find out the newest version: $RELEASES/latest does not lead to a release" ;;
  esac
}

is_installed() {
  [ "$("$wtctl" --version 2>/dev/null)" = "wtctl $version" ]
}

already_installed() {
  echo "wtctl $version is installed already as $wtctl"
  say_how_to_find_it
  # An earlier run can have ended before it started the server again.
  case "$("$wtctl" server status --json 2>/dev/null)" in
    *'"running":false'*) say_how_to_start ;;
  esac
  exit 0
}

# Waits until no other run replaces wtctl in this folder. The lock is a link whose target is
# the ID of the process that has it, so the two are always there together.
lock() {
  previous=''
  gone=0
  until ln -sn "$$" "$lock" 2>/dev/null; do
    owner="$(readlink "$lock" || true)"
    if [ -z "$owner" ]; then
      # The other run has just ended, or there can be no link here at all.
      gone=$((gone + 1))
      [ "$gone" -lt 100 ] || fail "cannot create the link $lock"
      continue
    fi
    [ "$owner" = "$previous" ] || waited=0
    previous="$owner"
    # One that was killed has left it behind. Its ID can belong to another program by now, and no
    # run needs the lock for two minutes.
    if ! kill -0 "$owner" 2>/dev/null || [ "$waited" -ge 120 ]; then
      # Meanwhile, the next run can have it.
      [ "$(readlink "$lock")" != "$owner" ] || rm -f "$lock"
      continue
    fi
    [ "$waited" != 0 ] || echo "Waiting for another run that installs wtctl into $folder"
    waited=$((waited + 1))
    sleep 1
  done
  has_lock=true
}

# When the terminal is gone, the shell of macOS can mix what it could not print into the output
# of a command that is read here. So this reads none.
unlock() {
  ! $has_lock || rm -f "$lock"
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

say_how_to_find_it() {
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
}

say_how_to_start() {
  echo
  echo 'Next, start the server of wtctl:'
  echo '  wtctl server start           # until the machine restarts'
  echo '  wtctl server auto-start on   # now, and each time you log in'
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
