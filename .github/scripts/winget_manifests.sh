#!/usr/bin/env bash
# Write the winget manifests for a release.
#
#   winget_manifests.sh VERSION AMD64_SHA256 ARM64_SHA256 REPOSITORY RELEASE_DATE OUTDIR
#
# REPOSITORY is owner/name on GitHub, and the package is owner.buttercandy.
# The workflow sends the three files to microsoft/winget-pkgs, so that
#
#   winget install owner.buttercandy
#
# installs the release's exe for the machine's architecture. winget calls a
# bare exe a portable package: it keeps the file under
# %LOCALAPPDATA%\Microsoft\WinGet\Packages, puts the command `buttercandy` on
# the PATH, and lists the program under Installed apps so that it can be
# removed. It adds no Start menu entry. A copy winget installed leaves
# updating to winget (src/update/install.rs): `winget upgrade buttercandy`.
set -euo pipefail

usage="usage: winget_manifests.sh VERSION AMD64_SHA256 ARM64_SHA256 REPOSITORY RELEASE_DATE OUTDIR"
version="${1:?$usage}"
amd64="${2:?missing the SHA-256 of the x64 exe}"
arm64="${3:?missing the SHA-256 of the ARM64 exe}"
repo="${4:?missing the repository}"
date="${5:?missing the release date}"
out="${6:?missing the output directory}"

if ! printf '%s' "$version" | grep -qE '^[0-9]+\.[0-9]+\.[0-9]+$'; then
  echo "winget_manifests.sh: '$version' is not a release version" >&2
  exit 1
fi
for sha in "$amd64" "$arm64"; do
  if ! printf '%s' "$sha" | grep -qE '^[0-9A-Fa-f]{64}$'; then
    echo "winget_manifests.sh: '$sha' is not a SHA-256" >&2
    exit 1
  fi
done
if ! printf '%s' "$repo" | grep -qE '^[A-Za-z0-9-]+/[A-Za-z0-9._-]+$'; then
  echo "winget_manifests.sh: '$repo' is not owner/name" >&2
  exit 1
fi
if ! printf '%s' "$date" | grep -qE '^[0-9]{4}-[0-9]{2}-[0-9]{2}$'; then
  echo "winget_manifests.sh: '$date' is not a date as YYYY-MM-DD" >&2
  exit 1
fi

owner="${repo%%/*}"
package="$owner.buttercandy"
url="https://github.com/$repo"
schema="1.12.0"
# winget-pkgs writes its hashes in capitals.
amd64="$(printf '%s' "$amd64" | tr 'a-f' 'A-F')"
arm64="$(printf '%s' "$arm64" | tr 'a-f' 'A-F')"

mkdir -p "$out"

cat > "$out/$package.yaml" <<EOF
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.version.$schema.schema.json
PackageIdentifier: $package
PackageVersion: $version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: $schema
EOF

# The first command names the link winget makes, so the program is run as
# `buttercandy` whatever the download is called. The exes are built against
# the Visual C++ runtime, which nearly every machine has; naming it has
# winget install it on one that does not.
cat > "$out/$package.installer.yaml" <<EOF
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.installer.$schema.schema.json
PackageIdentifier: $package
PackageVersion: $version
InstallerType: portable
Commands:
- buttercandy
ReleaseDate: $date
Installers:
- Architecture: x64
  InstallerUrl: $url/releases/download/$version/buttercandy-windows-amd64.exe
  InstallerSha256: $amd64
  Dependencies:
    PackageDependencies:
    - PackageIdentifier: Microsoft.VCRedist.2015+.x64
- Architecture: arm64
  InstallerUrl: $url/releases/download/$version/buttercandy-windows-arm64.exe
  InstallerSha256: $arm64
  Dependencies:
    PackageDependencies:
    - PackageIdentifier: Microsoft.VCRedist.2015+.arm64
ManifestType: installer
ManifestVersion: $schema
EOF

cat > "$out/$package.locale.en-US.yaml" <<EOF
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.defaultLocale.$schema.schema.json
PackageIdentifier: $package
PackageVersion: $version
PackageLocale: en-US
Publisher: $owner
PublisherUrl: https://github.com/$owner
PublisherSupportUrl: $url/issues
Author: Parker Loflin
PackageName: buttercandy
PackageUrl: $url
License: AGPL-3.0-only
LicenseUrl: $url/blob/$version/LICENSE
Copyright: Copyright (C) 2026 Parker Loflin
ShortDescription: Music visualizer for system audio, music files and microphones
Moniker: buttercandy
Tags:
- audio
- music
- music-visualizer
- visualization
- visualizer
ReleaseNotesUrl: $url/releases/tag/$version
ManifestType: defaultLocale
ManifestVersion: $schema
EOF
