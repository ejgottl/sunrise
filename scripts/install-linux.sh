#!/usr/bin/env bash
# Build the desktop app and add it to your applications menu, for you alone. Made for any Linux desktop
# that follows the freedesktop.org rules, on Wayland or X11, such as Ubuntu's.
set -euo pipefail
unset CDPATH
cd -- "$(dirname -- "$0")/.."

program="$HOME/.local/bin/sunrise"
data="$HOME/.local/share"
if [[ ${XDG_DATA_HOME:-} == /* ]]; then
    data=$XDG_DATA_HOME # only counts as a whole path
fi
entry="$data/applications/sunrise.desktop"
icon="$data/icons/hicolor/scalable/apps/sunrise.svg"

usage() {
    cat <<END
usage: scripts/install-linux.sh [--uninstall]

Builds sunrise, and installs these three files:
  $program
  $entry
  $icon

  --uninstall  remove them again
  -h, --help   show this
END
}

# Tells the desktop to look again. Without these tools it notices by itself, but later.
refresh() {
    if command -v update-desktop-database >/dev/null && [[ -d "$data/applications" ]]; then
        update-desktop-database -q "$data/applications" || true
    fi
    if [[ -d "$data/icons/hicolor" ]]; then
        touch "$data/icons/hicolor" || true
    fi
}

action=install
case "$#:${1:-}" in
    0:) ;;
    1:--uninstall) action=uninstall ;;
    1:-h | 1:--help)
        usage
        exit
        ;;
    *)
        usage >&2
        exit 2
        ;;
esac
if [[ $(uname -s) != Linux ]]; then
    echo "error: this script is for Linux" >&2
    exit 1
fi
if ((EUID == 0)); then
    echo "error: run this as yourself, without sudo: it only installs for you" >&2
    exit 1
fi

if [[ $HOME != /* ]]; then
    echo "error: HOME is not a whole path: $HOME" >&2
    exit 1
fi

if [[ $action == uninstall ]]; then
    rm -fv "$program" "$entry" "$icon"
    refresh
    exit
fi

# These mean something else in a desktop entry.
if [[ $program == *[\"\`\$\\%[:cntrl:]]* ]]; then
    echo "error: cannot make a menu entry for a program in $program" >&2
    exit 1
fi
for file in "$program" "$entry" "$icon"; do
    if [[ -d $file ]]; then
        echo "error: there is a folder in the way: $file" >&2
        exit 1
    fi
done
if ! command -v cargo >/dev/null; then
    echo "error: building needs Rust: https://rustup.rs" >&2
    exit 1
fi
built=target/release/sunrise
rm -f "$built" # so that an old one is never installed
env -u CARGO_BUILD_TARGET cargo build --release --locked -p sunrise-app --bin sunrise --target-dir target

changed=$(mktemp)
trap 'rm -f "$changed" "$program.new"' EXIT
# The old program stays until the new one is complete.
install -Dm755 "$built" "$program.new"
mv -f "$program.new" "$program"
install -Dm644 web/icon.svg "$icon"
# The whole path, because the desktop may not look in ~/.local/bin.
grep -v '^Exec=' packaging/sunrise.desktop >"$changed"
printf 'Exec="%s"\n' "$program" >>"$changed"
install -Dm644 "$changed" "$entry"
refresh

echo "Installed sunrise. Look for it in your applications, or run: $program"
