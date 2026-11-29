#!/bin/sh
# Install the prebuilt astro-hd binary from GitHub Releases.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/nimblemo/astro-hd/main/scripts/install.sh | sh
#
# Environment variables:
#   VERSION      release tag, e.g. v0.6.0 (default: latest)
#   INSTALL_DIR  target directory (default: /usr/local/bin, or ~/.local/bin if not writable)
#
# Examples:
#   VERSION=v0.6.0 sh install.sh
#   INSTALL_DIR="$HOME/bin" sh install.sh

set -eu

REPO="nimblemo/astro-hd"
APP="astro-hd"
VERSION="${VERSION:-latest}"

err() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

fetch() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL --retry 3 "$1"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO - "$1"
    else
        err "curl or wget is required"
    fi
}

download() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL --retry 3 -o "$2" "$1"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$2" "$1"
    else
        err "curl or wget is required"
    fi
}

sha256() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | awk '{print $1}'
    else
        err "sha256sum or shasum is required"
    fi
}

case "$(uname -s)" in
    Linux) os_target="unknown-linux-gnu" ;;
    Darwin) os_target="apple-darwin" ;;
    *) err "unsupported operating system: $(uname -s)" ;;
esac

case "$(uname -m)" in
    x86_64 | amd64) arch_target="x86_64" ;;
    arm64 | aarch64) arch_target="aarch64" ;;
    *) err "unsupported architecture: $(uname -m)" ;;
esac

target="${arch_target}-${os_target}"
case "$target" in
    x86_64-unknown-linux-gnu | x86_64-apple-darwin | aarch64-apple-darwin) ;;
    *) err "no prebuilt binary for ${target}" ;;
esac

if [ "$VERSION" = "latest" ]; then
    VERSION="$(fetch "https://api.github.com/repos/${REPO}/releases/latest" \
        | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
    [ -n "$VERSION" ] || err "could not resolve the latest release tag"
fi

if [ -n "${INSTALL_DIR:-}" ]; then
    bindir="$INSTALL_DIR"
else
    existing="$(command -v "$APP" 2>/dev/null || true)"
    if [ -n "$existing" ]; then
        # Re-running the script updates the binary in place.
        bindir="$(dirname "$existing")"
        [ -w "$bindir" ] 2>/dev/null || err "found ${existing}, but ${bindir} is not writable (set INSTALL_DIR or re-run with sudo)"
    elif [ -w /usr/local/bin ] 2>/dev/null; then
        bindir="/usr/local/bin"
    else
        bindir="$HOME/.local/bin"
    fi
fi

target_bin="${bindir}/${APP}"
current_bin="$target_bin"
[ -x "$current_bin" ] || current_bin="$(command -v "$APP" 2>/dev/null || true)"

current_version=""
if [ -n "$current_bin" ] && [ -x "$current_bin" ]; then
    current_version="$("$current_bin" --version 2>/dev/null | awk 'NR == 1 {print $NF}')" || current_version=""
fi

if [ "$current_version" = "${VERSION#v}" ]; then
    printf '%s %s is already installed at %s\n' "$APP" "$VERSION" "$current_bin"
    exit 0
fi

tmpdir="$(mktemp -d)"
trap 'rm -rf "$tmpdir"' EXIT INT TERM

name="${APP}-${VERSION}-${target}"
base="https://github.com/${REPO}/releases/download/${VERSION}"

if [ -n "$current_version" ]; then
    printf 'updating %s %s -> %s at %s\n' "$APP" "$current_version" "$VERSION" "$target_bin"
else
    printf 'installing %s %s to %s\n' "$APP" "$VERSION" "$target_bin"
fi

download "${base}/${name}" "${tmpdir}/${APP}"
download "${base}/${name}.sha256" "${tmpdir}/${name}.sha256"

expected="$(awk '{print $1}' "${tmpdir}/${name}.sha256")"
actual="$(sha256 "${tmpdir}/${APP}")"
[ "$expected" = "$actual" ] || err "checksum mismatch for ${name}"

mkdir -p "$bindir" 2>/dev/null || err "cannot create ${bindir}"
[ -w "$bindir" ] || err "no write permission for ${bindir} (set INSTALL_DIR or re-run with sudo)"

chmod 755 "${tmpdir}/${APP}"
mv "${tmpdir}/${APP}" "$target_bin"

if [ -n "$current_version" ]; then
    printf 'updated %s %s -> %s at %s\n' "$APP" "$current_version" "$VERSION" "$target_bin"
else
    printf 'installed %s %s at %s\n' "$APP" "$VERSION" "$target_bin"
fi
case ":${PATH}:" in
    *":${bindir}:"*) ;;
    *) printf 'note: %s is not in PATH\n' "$bindir" ;;
esac
