#!/bin/sh
# Ganti placeholder OWNER/karsa dengan repo GitHub kamu. Pakai: sh scripts/set-repo.sh user/repo
set -eu
repo="${1:-}"
echo "$repo" | grep -Eq '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$' || { echo "pakai: sh scripts/set-repo.sh user/repo" >&2; exit 1; }
cd "$(dirname "$0")/.."
for f in Cargo.toml install.sh install.ps1 README.md; do
  sed "s|OWNER/karsa|$repo|g" "$f" > "$f.tmp" && cat "$f.tmp" > "$f" && rm "$f.tmp"
done
echo "repo diatur ke $repo"
