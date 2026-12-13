#!/usr/bin/env bash
# Print the body of a GitHub Release.
#
#   release_notes.sh VERSION WINDOWS_SIGNED MACOS_SIGNED [OFFERED] > release-notes.md
#
# If HISTORY.md has a "## VERSION" section it leads the notes. The downloads
# follow as a list, not a table: GitHub's card for a release draws a table
# whole, so one near the top runs off the card. Then comes a line for each
# system whose build is not signed.
# OFFERED is true when the release carries a signed update manifest, which
# installed copies update themselves from.
# GitHub keeps the line breaks of a release body, so each paragraph below is
# one long line.
set -euo pipefail

version="${1:?usage: release_notes.sh VERSION WINDOWS_SIGNED MACOS_SIGNED [OFFERED]}"
windows_signed="${2:-false}"
macos_signed="${3:-false}"
offered="${4:-false}"

if [ -f HISTORY.md ]; then
  # The section runs to the next "## " heading. Comparing the second field
  # with the version accepts a dated heading and keeps 1.2.1 from matching
  # 1.2.10.
  history="$(awk -v ver="$version" '
    $1 == "##" && $2 == ver { cap = 1; next }
    cap && /^## / { exit }
    cap { print }
  ' HISTORY.md | sed '/./,$!d')"
  if [ -n "$history" ]; then
    printf '%s\n\n' "$history"
  else
    echo "::warning::HISTORY.md has no section for $version; the notes list the downloads only." >&2
  fi
fi

cat <<'EOF'
## Downloads

- Windows, x64: `buttercandy-windows-amd64-setup.exe`, or the program by itself, `buttercandy-windows-amd64.exe`
- Windows, ARM64: `buttercandy-windows-arm64-setup.exe`, or the program by itself, `buttercandy-windows-arm64.exe`
- macOS 11 or newer, Apple silicon and Intel: `buttercandy-macos-universal.dmg`
- Linux, x64: `buttercandy-linux-amd64.tar.gz`
- Linux, ARM64: `buttercandy-linux-arm64.tar.gz`

`SHA256SUMS` holds the checksum of each file.

- **Windows:** run the `-setup.exe` for your system. It installs buttercandy for you alone, with a Start menu entry and, if you tick the box, a desktop shortcut, and asks for no administrator. The other `.exe` is the program by itself, to run from wherever you save it.
- **macOS:** open the disk image and drag buttercandy to Applications. Capturing system audio needs macOS 14.6 or newer; before that, files, the demo track and the microphone all work.
- **Linux:** unpack, then run `./buttercandy --install-desktop` once to add it to the applications menu. It needs a Vulkan driver and glibc 2.39 or newer (Ubuntu 24.04, Fedora 40, Debian 13).
- **Homebrew (macOS):** `brew install --cask ptweezy/tap/buttercandy`.
EOF

if [ "$offered" = "true" ]; then
  cat <<'EOF'

Installed copies of buttercandy update themselves to this release within a few hours, and it starts the next time they are opened. `buttercandy-macos-universal.app.tar.gz`, `update.json` and `update.json.sig` are what they update from; there is no need to download them.
EOF
fi

if [ "$windows_signed" != "true" ]; then
  cat <<'EOF'

The Windows builds are not code-signed. SmartScreen will say it protected your PC: choose **More info**, then **Run anyway**.
EOF
fi

if [ "$macos_signed" != "true" ]; then
  cat <<'EOF'

The macOS build is not signed by an identified developer, so macOS will refuse to open it the first time. Try to open it once, then go to **System Settings › Privacy & Security** and choose **Open Anyway**.
EOF
fi
