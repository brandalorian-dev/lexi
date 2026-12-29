#!/usr/bin/env bash
# Packs the app as it is published (M3_PLAN section 3.10), for the system it runs on: a
# compressed folder with the app, the licenses and a short text. On Windows it runs in Git
# Bash. Needs the release build first:
#   pnpm --dir app tauri build --no-bundle && scripts/package.sh FOLDER
# It writes FOLDER/lexi-VERSION-linux-x86_64.tar.gz or FOLDER/lexi-VERSION-windows-x86_64.zip
# and prints its path. LEXI_BUILD names a build that is only for trying out, such as a
# commit: it goes into the name.
set -euo pipefail
out=$(realpath "${1:?name the folder for the download}")
cd "$(dirname "$0")/.."

case "$(uname -s)" in
  Linux) system=linux app=lexi-app ;;
  MINGW* | MSYS*) system=windows app=lexi-app.exe ;;
  *) echo "package.sh: not for this system" >&2; exit 1 ;;
esac
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
name="lexi-$version${LEXI_BUILD:+-$LEXI_BUILD}-$system-$(uname -m)"
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

mkdir "$work/$name"
install -m 755 "${CARGO_TARGET_DIR:-target}/release/$app" "$work/$name/$app"
install -m 644 LICENSE NOTICE "$work/$name/"
install -m 644 app/dist/licenses/third-party.txt "$work/$name/THIRD-PARTY-NOTICES.txt"
# The part about the system goes where its mark is.
sed -e "/^@SYSTEM@$/{r scripts/readme/$system.txt" -e "d}" scripts/readme/all.txt |
  sed "s/@VERSION@/$version/g" > "$work/$name/README.txt"
chmod 644 "$work/$name/README.txt"

if [ "$system" = linux ]; then
  file="$name.tar.gz"
  tar -C "$work" --owner=0 --group=0 --numeric-owner -czf "$out/$file" "$name"
else
  file="$name.zip"
  # Windows' own tar, which can write a zip file.
  (cd "$work" && "$(cygpath "$SYSTEMROOT")/System32/tar.exe" -a -cf "$file" "$name" && mv "$file" "$out/")
fi
echo "$out/$file"
