#!/bin/sh
# Install the latest prebuilt vtop2 on Linux (x86_64 or aarch64).
#
#   curl -LsSf https://raw.githubusercontent.com/voquanghoa/vtop2/main/install.sh | sh
#
# It downloads the release archive from GitHub Releases, checks its SHA-256
# checksum and copies `vtop2` to the install directory. It needs only
# curl (or wget), tar, xz and sha256sum, and it does not use sudo.
#
# Environment variables:
#   VTOP2_VERSION      Version to install, for example 0.1.0 (default: latest)
#   VTOP2_INSTALL_DIR  Where to put the binary (default: $HOME/.local/bin)
#
# On macOS use Homebrew: brew install voquanghoa/tap/vtop2

set -eu

REPO="voquanghoa/vtop2"

say() { printf '%s\n' "$*"; }
fail() {
    printf 'install.sh: error: %s\n' "$*" >&2
    exit 1
}
have() { command -v "$1" >/dev/null 2>&1; }

# --- Platform ---------------------------------------------------------------

os=$(uname -s)
if [ "$os" != "Linux" ]; then
    fail "this script supports Linux only (found $os). On macOS run: brew install voquanghoa/tap/vtop2"
fi

case $(uname -m) in
    x86_64 | amd64) arch="x86_64" ;;
    aarch64 | arm64) arch="aarch64" ;;
    *) fail "unsupported CPU: $(uname -m). vtop2 has builds for x86_64 and aarch64." ;;
esac

# --- Tools ------------------------------------------------------------------

if have curl; then
    download() { curl --proto '=https' --tlsv1.2 -fsSL -o "$2" "$1"; }
elif have wget; then
    download() { wget --https-only -q -O "$2" "$1"; }
else
    fail "curl or wget is needed. On Ubuntu or Debian: sudo apt install curl"
fi

have tar || fail "tar is needed. On Ubuntu or Debian: sudo apt install tar"
have xz || fail "xz is needed to unpack the archive. On Ubuntu or Debian: sudo apt install xz-utils"
have sha256sum || fail "sha256sum is needed (package coreutils)"

# --- Download ---------------------------------------------------------------

name="vtop2-${arch}-unknown-linux-musl"
archive="${name}.tar.xz"

if [ -n "${VTOP2_VERSION:-}" ]; then
    version="${VTOP2_VERSION#v}"
    base="https://github.com/${REPO}/releases/download/v${version}"
else
    version="latest"
    base="https://github.com/${REPO}/releases/latest/download"
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT INT TERM

say "Downloading vtop2 ($version, $arch)..."
download "${base}/${archive}" "${tmp}/${archive}" ||
    fail "could not download ${base}/${archive}. Check the version and your network."
download "${base}/${archive}.sha256" "${tmp}/${archive}.sha256" ||
    fail "could not download the checksum file ${archive}.sha256"

say "Checking the checksum..."
(cd "$tmp" && sha256sum -c "${archive}.sha256" >/dev/null 2>&1) ||
    fail "the checksum of ${archive} does not match. The download is damaged, so nothing was installed."

# --- Install ----------------------------------------------------------------

tar -xJf "${tmp}/${archive}" -C "$tmp"
[ -f "${tmp}/${name}/vtop2" ] || fail "the archive does not contain ${name}/vtop2"

dir="${VTOP2_INSTALL_DIR:-$HOME/.local/bin}"
mkdir -p "$dir" || fail "could not create $dir"
cp "${tmp}/${name}/vtop2" "${dir}/vtop2.new" || fail "could not write to $dir"
chmod 755 "${dir}/vtop2.new"
mv -f "${dir}/vtop2.new" "${dir}/vtop2"

say "Installed: $("${dir}/vtop2" --version) -> ${dir}/vtop2"

case ":${PATH}:" in
    *":${dir}:"*) say "Run it with: vtop2" ;;
    *)
        say ""
        say "${dir} is not in your PATH. Add it for this session with:"
        say "  export PATH=\"${dir}:\$PATH\""
        say "To keep it, add that line to ~/.bashrc (or your shell's startup file)."
        say "Or run vtop2 now with: ${dir}/vtop2"
        ;;
esac
