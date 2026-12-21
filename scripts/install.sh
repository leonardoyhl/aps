#!/bin/sh
set -eu

repo=leonardoyhl/aps
install_dir=${APS_INSTALL_DIR:-"$HOME/.local/bin"}
version=${APS_VERSION:-latest}

fail() { printf 'aps install: %s\n' "$*" >&2; exit 1; }
command -v curl >/dev/null 2>&1 || fail 'curl is required'
command -v tar >/dev/null 2>&1 || fail 'tar is required'

case $(uname -s) in
    Linux)
        os=linux
        command -v getconf >/dev/null 2>&1 && getconf GNU_LIBC_VERSION >/dev/null 2>&1 \
            || fail 'Linux releases require glibc (GNU libc)'
        ;;
    Darwin) os=macos ;;
    *) fail 'unsupported OS; use the Windows release archive on GitHub' ;;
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

if [ "$version" = latest ]; then
    latest_url=$(curl -fsSL -o /dev/null -w '%{url_effective}' "https://github.com/$repo/releases/latest") \
        || fail 'cannot resolve the latest release'
    version=${latest_url##*/}
fi
case $version in v*) ;; *) version=v$version ;; esac
case ${version#v} in ''|*[!0-9A-Za-z.+-]*) fail 'invalid version' ;; esac
archive=aps-${version#v}-$platform.tar.gz
base=https://github.com/$repo/releases/download/$version
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

curl -fsSL "$base/$archive" -o "$work/$archive" || fail 'release archive download failed'
curl -fsSL "$base/SHA256SUMS" -o "$work/SHA256SUMS" || fail 'checksum download failed'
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

# Pick the startup file that the user's login or interactive shell reads. The
# installer runs in a child shell (for example, through `curl | sh`), so it
# cannot change the caller's current PATH. Updating this file makes the change
# apply automatically to future terminals.
pick_profile() {
    shell_name=${SHELL:-}
    shell_name=${shell_name##*/}
    case "$shell_name:$(uname -s)" in
        zsh:Darwin) printf '%s/.zprofile\n' "$HOME" ;;
        zsh:*) printf '%s/.zshrc\n' "$HOME" ;;
        bash:Darwin) printf '%s/.bash_profile\n' "$HOME" ;;
        bash:*) printf '%s/.bashrc\n' "$HOME" ;;
        *) printf '%s/.profile\n' "$HOME" ;;
    esac
}

configure_path() {
    profile=$(pick_profile)
    begin_marker='# >>> aps installer >>>'
    end_marker='# <<< aps installer <<<'

    # Keep the generated line valid when APS_INSTALL_DIR contains shell
    # punctuation. Newlines are rejected because they cannot represent one
    # PATH entry safely in a startup file.
    if printf '%s' "$install_dir" | LC_ALL=C grep -q '[[:cntrl:]]'; then
        fail 'APS_INSTALL_DIR cannot contain control characters'
    fi
    quoted_install_dir=$(printf '%s' "$install_dir" | sed "s/'/'\\\\''/g")
    path_line="export PATH='$quoted_install_dir':\"\$PATH\""

    if [ -f "$profile" ] && grep -F "$begin_marker" "$profile" >/dev/null 2>&1; then
        if ! APS_PATH_LINE="$path_line" awk -v begin="$begin_marker" -v end="$end_marker" '
            BEGIN { in_block = 0; inserted = 0 }
            $0 == begin {
                if (!inserted) {
                    print begin
                    print ENVIRON["APS_PATH_LINE"]
                    print end
                    inserted = 1
                }
                in_block = 1
                next
            }
            $0 == end {
                if (in_block) {
                    in_block = 0
                    next
                }
            }
            !in_block { print }
            END {
                if (in_block || !inserted) exit 1
            }
        ' "$profile" > "$work/profile"; then
            fail "cannot update PATH in $profile"
        fi
        if ! mv "$work/profile" "$profile"; then
            fail "cannot update PATH in $profile"
        fi
        path_action=updated
    elif [ -f "$profile" ] && grep -F "$path_line" "$profile" >/dev/null 2>&1; then
        path_action=configured
    else
        if ! {
            printf '\n%s\n%s\n%s\n' "$begin_marker" "$path_line" "$end_marker"
        } >> "$profile"; then
            fail "cannot update PATH in $profile"
        fi
        path_action=added
    fi
}

configure_path
printf 'Installed aps %s to %s/aps\n' "$version" "$install_dir"
case "$path_action" in
    added) printf 'Added %s to PATH in %s. Open a new terminal to use aps.\n' "$install_dir" "$profile" ;;
    updated) printf 'Updated PATH in %s. Open a new terminal to use aps.\n' "$profile" ;;
    configured) printf 'PATH is already configured in %s.\n' "$profile" ;;
esac
case :$PATH: in
    *:"$install_dir":*) ;;
    *) printf 'To use aps in this terminal, run: . %s\n' "$profile" ;;
esac
