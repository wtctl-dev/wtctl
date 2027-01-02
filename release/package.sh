#!/usr/bin/env bash
# Builds wtctl for a release, and packs it with the licences of all that is in it:
#
#   release/package.sh <target> <THIRD-PARTY-LICENSES> <folder>
#
# The target has to be one that this machine can run. The archive goes into the folder.
set -euo pipefail

target="$1"
licenses="$(realpath "$2")"
mkdir -p "$3"
folder="$(realpath "$3")"
cd "$(dirname "$0")/.."

# Only such a wtctl looks for a newer version.
WTCTL_RELEASE=1 cargo build --release --locked --target "$target"

contents="$(mktemp -d)"
trap 'rm -rf "$contents"' EXIT
install -m 755 "target/$target/release/wtctl" "$contents/wtctl"
install -m 644 LICENSE "$contents/LICENSE"
install -m 644 "$licenses" "$contents/THIRD-PARTY-LICENSES"
install -m 644 "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" \
  "$contents/RUST-LIBRARY-LICENSES.html"

"$contents/wtctl" --version
case "$target" in
  # It must not need a library of the system that has built it.
  *-linux-musl) if ldd "$contents/wtctl" 2>/dev/null | grep '=>'; then exit 1; fi ;;
  # Without a signature, no Mac with Apple silicon runs it. The linker makes one.
  # That for an Intel processor has none, and needs none.
  aarch64-apple-darwin) codesign --verify --verbose "$contents/wtctl" ;;
esac

# macOS would add files with the extended attributes.
COPYFILE_DISABLE=1 tar -czf "$folder/wtctl-$target.tar.gz" -C "$contents" \
  wtctl LICENSE THIRD-PARTY-LICENSES RUST-LIBRARY-LICENSES.html
