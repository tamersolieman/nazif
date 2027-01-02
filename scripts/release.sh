#!/bin/bash
# Publishes a release whose file names carry the version, then points the README
# download buttons at them.
#
#   scripts/release.sh <notes.md> <Mac .dmg> <Windows setup .exe> [more files]
set -euo pipefail
[ $# -ge 3 ] || { echo "usage: $0 <notes.md> <dmg> <setup.exe> [more files]" >&2; exit 1; }
notes=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
dmg=$2 exe=$3
shift 3
cd "$(dirname "$0")/.."

version=$(node -p "require('./package.json').version")
git diff --quiet HEAD || { echo "commit your changes first" >&2; exit 1; }
git fetch -q origin main
git merge-base --is-ancestor origin/main HEAD || { echo "merge origin/main first" >&2; exit 1; }

out=$(mktemp -d)
cp "$dmg" "$out/Nazif-$version.dmg"
cp "$exe" "$out/Nazif-$version-Windows-setup.exe"
for f in "$@"; do cp "$f" "$out/"; done

git push -q origin HEAD:main
gh release create "v$version" "$out"/* --target "$(git rev-parse HEAD)" --title "Nazif $version" --notes-file "$notes" --latest

base=https://github.com/tamersolieman/nazif/releases/download/v$version
sed -i.bak -E \
  -e "/download-mac\.svg/s|\]\(https://[^)]*\)$|]($base/Nazif-$version.dmg)|" \
  -e "/download-windows\.svg/s|\]\(https://[^)]*\)$|]($base/Nazif-$version-Windows-setup.exe)|" README.md
rm README.md.bak
for url in "$base/Nazif-$version.dmg" "$base/Nazif-$version-Windows-setup.exe"; do
  grep -qF "($url)" README.md || { echo "README button not updated: $url" >&2; exit 1; }
  curl -sfIL -o /dev/null "$url" || { echo "download fails: $url" >&2; exit 1; }
done
git diff --quiet README.md || git commit -qm "README: download Nazif $version" README.md
git push -q origin HEAD:main
echo "Released $version and updated the download buttons."
