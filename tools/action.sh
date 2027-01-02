#!/usr/bin/env bash
# Installs a released program, checks its SHA-256 and runs it. Used by action.yml.
set -euo pipefail

fail() { echo "::error::cspell-rs: $1"; exit 1; }

exe='' pack=tar.gz
case "$RUNNER_OS-$RUNNER_ARCH" in
  Linux-X64) target=x86_64-unknown-linux-musl ;;
  Linux-ARM64) target=aarch64-unknown-linux-musl ;;
  macOS-X64) target=x86_64-apple-darwin ;;
  macOS-ARM64) target=aarch64-apple-darwin ;;
  Windows-X64) target=x86_64-pc-windows-msvc exe=.exe pack=zip ;;
  Windows-ARM64) target=aarch64-pc-windows-msvc exe=.exe pack=zip ;;
  *) fail "there is no program for $RUNNER_OS $RUNNER_ARCH" ;;
esac

version=${CSPELL_RS_VERSION:-}
[ -n "$version" ] || version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$GITHUB_ACTION_PATH/Cargo.toml" | head -n 1)
version=${version#v}
[[ $version =~ ^(latest|[0-9]+\.[0-9]+\.[0-9]+)$ ]] || fail 'the version has to look like 0.1.1, or be "latest"'
from=https://github.com/tranhuuhuy297/cspell-rs/releases
if [ "$version" = latest ]; then from=$from/latest/download; else from=$from/download/v$version; fi

name=cspell-rs-$target
dir=$(mktemp -d "${RUNNER_TEMP//\\//}/cspell-rs.XXXXXX")
for file in "$name.$pack" SHA256SUMS; do
  curl -fsSL --proto '=https' --retry 3 --connect-timeout 30 --max-time 300 -o "$dir/$file" "$from/$file" || fail "cannot download $from/$file"
done
sum() { if command -v sha256sum > /dev/null; then sha256sum; else shasum -a 256; fi; }
want=$(awk -v file="$name.$pack" '$2 == file { print $1 }' "$dir/SHA256SUMS")
have=$(sum < "$dir/$name.$pack" | cut -d ' ' -f 1)
[ -n "$want" ] && [ "$want" = "$have" ] || fail "$name.$pack does not have the expected SHA-256"
# Git Bash has no unzip; the tar of Windows reads .zip files.
if [ "$pack" = zip ]; then tar=${SYSTEMROOT:-C:/Windows}/System32/tar.exe; else tar=tar; fi
"$tar" -xf "$dir/$name.$pack" -C "$dir"

# Later steps of the job can start the program too.
bin=$dir/$name
if [ -n "$exe" ]; then cygpath -w "$bin"; else echo "$bin"; fi >> "$GITHUB_PATH"

# Split at white space only; the program reads globs itself.
set -f
# shellcheck disable=SC2206
args=(${CSPELL_RS_ARGS:-.})

# Names of files in the output cannot be commands for the runner.
token=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
echo "::add-matcher::$GITHUB_ACTION_PATH/tools/action-matcher.json"
echo "::stop-commands::$token"
code=0
"$bin/cspell-rs$exe" lint --no-progress "${args[@]}" || code=$?
echo "::$token::"
echo '::remove-matcher owner=cspell-rs::'
exit "$code"
