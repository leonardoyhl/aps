#!/bin/sh
set -eu

repo=leonardoyhl/agent-provider-switch
install_dir=${APS_INSTALL_DIR:-"$HOME/.local/bin"}
version=${APS_VERSION:-latest}

fail() { printf 'aps install: %s\n' "$*" >&2; exit 1; }
command -v tar >/dev/null 2>&1 || fail 'tar is required'

case $(uname -s) in
    Linux)
        os=linux
        if command -v getconf >/dev/null 2>&1 && ! getconf GNU_LIBC_VERSION >/dev/null 2>&1; then
            fail 'Linux releases require glibc (GNU libc)'
        fi
        ;;
    Darwin) os=macos ;;
    *) fail 'unsupported OS; use the Windows release archive on Windows' ;;
esac
case $(uname -m) in
    x86_64|amd64) arch=x86_64 ;;
    arm64|aarch64) arch=arm64 ;;
    *) fail 'unsupported architecture' ;;
esac
if [ "$os" = linux ]; then
    platform=$os-$arch-gnu
else
    platform=$os-$arch
fi

# Authenticated gh can download releases from private repositories too.
use_gh=false
if command -v gh >/dev/null 2>&1 && gh auth status --hostname github.com >/dev/null 2>&1; then
    use_gh=true
fi
if [ "$version" = latest ]; then
    if [ "$use_gh" = true ]; then
        version=$(gh release view --repo "$repo" --json tagName --jq .tagName)
    else
        command -v curl >/dev/null 2>&1 || fail 'curl or authenticated gh is required'
        url=$(curl -fsSL -o /dev/null -w '%{url_effective}' "https://github.com/$repo/releases/latest") || fail 'cannot resolve latest release; private repositories require gh authentication'
        version=${url##*/}
    fi
fi
case $version in v*) ;; *) version=v$version ;; esac
case ${version#v} in ''|*[!0-9A-Za-z.+-]*) fail 'invalid version' ;; esac
archive=aps-${version#v}-$platform.tar.gz
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

if [ "$use_gh" = true ]; then
    gh release download "$version" --repo "$repo" --dir "$work" --pattern "$archive" --pattern SHA256SUMS
else
    command -v curl >/dev/null 2>&1 || fail 'curl is required'
    base=https://github.com/$repo/releases/download/$version
    curl -fsSL "$base/$archive" -o "$work/$archive" || fail 'download failed; private repositories require authenticated gh'
    curl -fsSL "$base/SHA256SUMS" -o "$work/SHA256SUMS" || fail 'checksum download failed'
fi
expected=$(awk -v name="$archive" '$2 == name { print $1 }' "$work/SHA256SUMS")
[ -n "$expected" ] || fail 'checksum missing for archive'
if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$work/$archive" | awk '{print $1}')
elif command -v shasum >/dev/null 2>&1; then
    actual=$(shasum -a 256 "$work/$archive" | awk '{print $1}')
else
    fail 'sha256sum or shasum is required'
fi
[ "$actual" = "$expected" ] || fail 'SHA-256 checksum mismatch'
tar -xzf "$work/$archive" -C "$work" aps
[ -f "$work/aps" ] && [ ! -L "$work/aps" ] || fail 'archive does not contain a regular aps binary'
mkdir -p "$install_dir"
install -m 755 "$work/aps" "$install_dir/aps"
printf 'Installed aps %s to %s/aps\n' "$version" "$install_dir"
case :$PATH: in
    *:"$install_dir":*) ;;
    *) printf 'Add %s to your PATH to use aps.\n' "$install_dir" ;;
esac
