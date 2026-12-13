#!/usr/bin/env bash
# Write the Windows icon file, for the installer and the Start menu entry.
#
#   windows_icon.sh BUTTERCANDY OUT.ico
#
# BUTTERCANDY is a build that runs on this machine. It draws the icon itself
# (--icon) at every size Windows asks for, as the macOS bundle's icon is
# drawn, so the two cannot drift from the logo in the app. An .ico file is a
# short table of contents followed by the images, which may be PNGs as they
# are (Windows Vista and later).
set -euo pipefail

bin="${1:?usage: windows_icon.sh BUTTERCANDY OUT.ico}"
out="${2:?missing the .ico to write}"

# The sizes the shell draws at 100% to 250% scaling, small to large.
sizes=(16 20 24 32 40 48 64 256)

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
for size in "${sizes[@]}"; do
  "$bin" --icon "$work/$size.png" --size "${size}x${size}"
  if [ ! -s "$work/$size.png" ]; then
    echo "windows_icon.sh: $bin drew no ${size}x${size} icon" >&2
    exit 1
  fi
done

# Numbers as bytes, least significant first.
u8() { printf '%b' "\\x$(printf '%02x' "$1")"; }
u16() {
  u8 $(($1 & 255))
  u8 $(($1 >> 8 & 255))
}
u32() {
  u16 $(($1 & 65535))
  u16 $(($1 >> 16 & 65535))
}

{
  # The header: reserved, 1 for an icon, and how many images follow.
  u16 0
  u16 1
  u16 "${#sizes[@]}"
  # One entry an image: width and height (0 stands for 256), no palette,
  # reserved, 1 plane, 32 bits a pixel, then its length and where it starts.
  offset=$((6 + 16 * ${#sizes[@]}))
  for size in "${sizes[@]}"; do
    bytes="$(wc -c < "$work/$size.png" | tr -d ' ')"
    u8 $((size % 256))
    u8 $((size % 256))
    u8 0
    u8 0
    u16 1
    u16 32
    u32 "$bytes"
    u32 "$offset"
    offset=$((offset + bytes))
  done
  for size in "${sizes[@]}"; do
    cat "$work/$size.png"
  done
} > "$out"
