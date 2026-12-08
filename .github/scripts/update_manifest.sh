#!/usr/bin/env bash
# Print a release's update manifest: for each build, the file the built-in
# updater installs it from, with its length and SHA-512.
#
#   update_manifest.sh VERSION DIST_DIR BASE_URL > update.json
#
# DIST_DIR holds the release's files; BASE_URL is where the release serves
# them, e.g. https://github.com/ptweezy/buttercandy/releases/download/1.2.3.
# The workflow signs the output with ML-DSA-87; the app reads it in
# src/update/feed.rs. Every build must be there, or the script fails.
set -euo pipefail

version="${1:?usage: update_manifest.sh VERSION DIST_DIR BASE_URL}"
dist="${2:?missing the directory of release files}"
base="${3:?missing the base URL}"

if ! printf '%s' "$version" | grep -qE '^[0-9]+\.[0-9]+\.[0-9]+$'; then
  echo "update_manifest.sh: '$version' is not a release version" >&2
  exit 1
fi

# The name a build goes by in the manifest, and the file it updates from.
# Windows updates from the program itself, and macOS from a tarball of the
# app rather than from the disk image.
builds=(
  "windows-amd64 buttercandy-windows-amd64.exe"
  "windows-arm64 buttercandy-windows-arm64.exe"
  "macos-universal buttercandy-macos-universal.app.tar.gz"
  "linux-amd64 buttercandy-linux-amd64.tar.gz"
  "linux-arm64 buttercandy-linux-arm64.tar.gz"
)

sha512() {
  if command -v sha512sum >/dev/null; then
    sha512sum -- "$1" | cut -d' ' -f1
  else
    shasum -a 512 -- "$1" | cut -d' ' -f1
  fi
}

assets='{}'
for build in "${builds[@]}"; do
  read -r name file <<<"$build"
  path="$dist/$file"
  if [ ! -s "$path" ]; then
    echo "update_manifest.sh: $path is missing" >&2
    exit 1
  fi
  size="$(wc -c <"$path" | tr -d ' ')"
  assets="$(jq --arg name "$name" --arg url "$base/$file" --arg sha "$(sha512 "$path")" --argjson size "$size" \
    '. + {($name): {url: $url, sha512: $sha, size: $size}}' <<<"$assets")"
done

jq -n --arg version "$version" --argjson assets "$assets" '{version: $version, assets: $assets}'
