#!/bin/sh
# Installer Karsa: prebuilt release bila tersedia, fallback cargo install dari source.
set -eu
REPO="${KARSA_REPO:-zyvex-star/karsa}"
VERSION="${KARSA_VERSION:-latest}"
INSTALL_DIR="${KARSA_INSTALL_DIR:-$HOME/.local/bin}"

have() { command -v "$1" >/dev/null 2>&1; }
say() { printf '%s\n' "$*"; }

case "$(uname -s)" in
  Linux) os="unknown-linux-gnu" ;;
  Darwin) os="apple-darwin" ;;
  *) os="unsupported" ;;
esac
case "$(uname -m)" in
  x86_64|amd64) arch="x86_64" ;;
  arm64|aarch64) arch="aarch64" ;;
  *) arch="unsupported" ;;
esac
# Termux (Android) tidak bisa menjalankan binary Linux glibc: build dari source.
[ -z "${TERMUX_VERSION:-}" ] || os="android"
target="$arch-$os"
asset="karsa-$target.tar.gz"
if [ "$VERSION" = "latest" ]; then base="https://github.com/$REPO/releases/latest/download"; else base="https://github.com/$REPO/releases/download/v${VERSION#v}"; fi

download() {
  if have curl; then curl -fsSL "$1" -o "$2";
  elif have wget; then wget -q "$1" -O "$2";
  else return 1; fi
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT INT TERM
mkdir -p "$INSTALL_DIR"
if download "$base/$asset" "$tmp/$asset"; then
  if download "$base/SHA256SUMS" "$tmp/SHA256SUMS"; then
    want=$(grep " $asset$" "$tmp/SHA256SUMS" | head -n 1 | awk '{print $1}')
    if have sha256sum; then got=$(sha256sum "$tmp/$asset" | awk '{print $1}'); else got=$(shasum -a 256 "$tmp/$asset" | awk '{print $1}'); fi
    [ -n "$want" ] && [ "$want" = "$got" ] || { say "checksum SHA256 tidak cocok" >&2; exit 1; }
    say "✓ checksum SHA256 cocok"
  fi
  tar -xzf "$tmp/$asset" -C "$tmp"
  [ -f "$tmp/karsa" ] || { say "arsip tidak berisi binary karsa" >&2; exit 1; }
  chmod 755 "$tmp/karsa"
  cp "$tmp/karsa" "$INSTALL_DIR/karsa.tmp"
  mv -f "$INSTALL_DIR/karsa.tmp" "$INSTALL_DIR/karsa"
  say "✓ Karsa terpasang: $INSTALL_DIR/karsa"
else
  say "Binary release belum tersedia; membangun dari source…"
  have cargo || { say "Rust/cargo dibutuhkan untuk build dari source." >&2; exit 1; }
  KARSA_DEFAULT_REPO="$REPO" cargo install --locked --git "https://github.com/$REPO" karsa --root "$tmp/cargo"
  cp "$tmp/cargo/bin/karsa" "$INSTALL_DIR/karsa"
  chmod 755 "$INSTALL_DIR/karsa"
fi

for py in python3 python; do
  if have "$py" && "$py" -c 'import sys;sys.exit(0 if sys.version_info >= (3,9) else 1)' 2>/dev/null; then break; fi
done
say "Selesai. Pastikan $INSTALL_DIR ada di PATH, lalu jalankan: karsa"
