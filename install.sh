#!/bin/sh
# Installer Karsa: prebuilt release bila tersedia, fallback cargo install dari source.
set -eu
REPO="${KARSA_REPO:-zyvex-star/karsa}"
VERSION="${KARSA_VERSION:-latest}"
# Di Termux, $PREFIX/bin sudah ada di PATH sehingga `karsa` langsung bisa dipanggil.
if [ -n "${TERMUX_VERSION:-}" ] && [ -n "${PREFIX:-}" ]; then default_dir="$PREFIX/bin"; else default_dir="$HOME/.local/bin"; fi
INSTALL_DIR="${KARSA_INSTALL_DIR:-$default_dir}"

have() { command -v "$1" >/dev/null 2>&1; }

# Animasi hanya di terminal interaktif; di CI atau file log tampil teks biasa.
if [ -t 1 ] && [ "${TERM:-}" != "dumb" ]; then
  anim=1
  c1="$(printf '\033[38;5;214m')"; c2="$(printf '\033[38;5;80m')"
  ok="$(printf '\033[32m')"; bad="$(printf '\033[31m')"; dim="$(printf '\033[2m')"; off="$(printf '\033[0m')"
else
  anim=0; c1=""; c2=""; ok=""; bad=""; dim=""; off=""
fi
say() { printf '%s\n' "$*"; }
nap() { [ "$anim" = 0 ] || sleep "$1" 2>/dev/null || true; }
done_line() { printf '  %s✓%s %s\n' "$ok" "$off" "$*"; }

banner() {
  say ""
  for line in \
    ' _  __   _   ___  ___   _   ' \
    '| |/ /  /_\ | _ \/ __| /_\  ' \
    '| '"'"' <  / _ \|   /\__ \/ _ \ ' \
    '|_|\_\/_/ \_\_|_\|___/_/ \_\'
  do
    printf '  %s%s%s\n' "$c1" "$line" "$off"
    nap 0.08
  done
  printf '  %s✦ AI coding agent di terminal%s\n\n' "$c2" "$off"
}

# spin "judul" perintah... : jalankan di belakang sambil menampilkan spinner dan waktu.
spin() {
  title="$1"; shift
  log="$tmp/step.log"
  if [ "$anim" = 0 ]; then
    say "  … $title"
    if "$@" >"$log" 2>&1; then done_line "$title"; return 0; fi
    return 1
  fi
  cols=$( (stty size </dev/tty) 2>/dev/null | awk '{print $2}')
  [ -n "$cols" ] && [ "$cols" -gt 0 ] || cols=60
  start=$(date +%s)
  "$@" >"$log" 2>&1 &
  child=$!
  i=0
  while kill -0 "$child" 2>/dev/null; do
    case $((i % 10)) in
      0) f='⠋' ;; 1) f='⠙' ;; 2) f='⠹' ;; 3) f='⠸' ;; 4) f='⠼' ;;
      5) f='⠴' ;; 6) f='⠦' ;; 7) f='⠧' ;; 8) f='⠇' ;; *) f='⠏' ;;
    esac
    s=$(($(date +%s) - start))
    if [ "$s" -ge 60 ]; then t="$((s / 60))m $((s % 60))s"; else t="${s}s"; fi
    # Nama paket yang sedang dikompilasi, supaya terlihat prosesnya maju.
    now=$(awk '$1 == "Compiling" {n=$2} END {print n}' "$log" 2>/dev/null)
    text="$title · $t"
    [ -z "$now" ] || text="$text · $now"
    text=$(printf '%.*s' $((cols - 6)) "$text")
    printf '\r\033[K  %s%s%s %s' "$c1" "$f" "$off" "$text"
    i=$((i + 1))
    sleep 0.1 2>/dev/null || sleep 1
  done
  printf '\r\033[K'
  status=0
  wait "$child" || status=$?
  child=""
  [ "$status" -eq 0 ] || return "$status"
  done_line "$title"
}
fail() {
  printf '  %s✗ %s%s\n' "$bad" "$1" "$off" >&2
  [ ! -s "$tmp/step.log" ] || tail -n 15 "$tmp/step.log" >&2
  exit 1
}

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

child=""
tmp="$(mktemp -d)"
cleanup() {
  [ -z "$child" ] || kill "$child" 2>/dev/null || true
  rm -rf "$tmp"
}
trap cleanup EXIT
trap 'printf "\n  dibatalkan\n" >&2; exit 130' INT TERM
mkdir -p "$INSTALL_DIR"

# Salin lewat file sementara supaya binary lama tidak rusak bila terputus.
place() {
  cp "$1" "$INSTALL_DIR/karsa.tmp"
  chmod 755 "$INSTALL_DIR/karsa.tmp"
  mv -f "$INSTALL_DIR/karsa.tmp" "$INSTALL_DIR/karsa"
}

banner
done_line "perangkat: $target"

if [ "$os" != "android" ] && spin "mengunduh Karsa" download "$base/$asset" "$tmp/$asset"; then
  if download "$base/SHA256SUMS" "$tmp/SHA256SUMS" 2>/dev/null; then
    want=$(grep " $asset$" "$tmp/SHA256SUMS" | head -n 1 | awk '{print $1}')
    if have sha256sum; then got=$(sha256sum "$tmp/$asset" | awk '{print $1}'); else got=$(shasum -a 256 "$tmp/$asset" | awk '{print $1}'); fi
    [ -n "$want" ] && [ "$want" = "$got" ] || fail "checksum SHA256 tidak cocok"
    done_line "checksum SHA256 cocok"
  fi
  tar -xzf "$tmp/$asset" -C "$tmp"
  [ -f "$tmp/karsa" ] || fail "arsip tidak berisi binary karsa"
  place "$tmp/karsa"
else
  if [ "$os" = "android" ]; then
    have cargo && have git || fail "pasang dulu: pkg install rust git python"
    # Hemat RAM di HP, dan simpan hasil build agar update berikutnya lebih cepat.
    export CARGO_PROFILE_RELEASE_LTO=false CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
    export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/karsa-build}"
    ! have termux-wake-lock || termux-wake-lock || true
    say "  ${dim}membangun dari source, bisa beberapa menit${off}"
  else
    have cargo || fail "binary belum tersedia; pasang Rust/cargo untuk build dari source"
  fi
  export KARSA_DEFAULT_REPO="$REPO"
  spin "membangun Karsa" cargo install --locked --git "https://github.com/$REPO" karsa --root "$tmp/cargo" || fail "build gagal"
  place "$tmp/cargo/bin/karsa"
fi

have python3 || have python || say "  ${bad}!${off} Python 3.9+ belum ada; Karsa membutuhkannya"
say ""
printf '  %s🎉 Karsa siap dipakai%s  (%s)\n' "$ok" "$off" "$INSTALL_DIR/karsa"
case ":$PATH:" in
  *":$INSTALL_DIR:"*) say "  Jalankan: ${c2}karsa${off}" ;;
  *) say "  Tambahkan ke PATH:  export PATH=\"$INSTALL_DIR:\$PATH\"" ;;
esac
