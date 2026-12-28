#!/usr/bin/env bash
# Packs the app for Linux as it is published (M3_PLAN section 3.10): a compressed folder with
# the app, the licenses and a short text. Needs the release build first:
#   pnpm --dir app tauri build --no-bundle && scripts/package-linux.sh FOLDER
# It writes FOLDER/lexi-VERSION-linux-x86_64.tar.gz and prints its path. LEXI_BUILD names a
# build that is only for trying out, such as a commit: it goes into the name.
set -euo pipefail
out=$(realpath "${1:?name the folder for the download}")
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
name="lexi-$version${LEXI_BUILD:+-$LEXI_BUILD}-linux-$(uname -m)"
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

mkdir "$work/$name"
install -m 755 "${CARGO_TARGET_DIR:-target}/release/lexi-app" "$work/$name/lexi-app"
install -m 644 LICENSE NOTICE "$work/$name/"
install -m 644 app/dist/licenses/third-party.txt "$work/$name/THIRD-PARTY-NOTICES.txt"
sed "s/@VERSION@/$version/g" scripts/linux-readme.txt > "$work/$name/README.txt"
chmod 644 "$work/$name/README.txt"

tar -C "$work" --owner=0 --group=0 --numeric-owner -czf "$out/$name.tar.gz" "$name"
echo "$out/$name.tar.gz"
