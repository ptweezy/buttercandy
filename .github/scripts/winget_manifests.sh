#!/usr/bin/env bash
# Write the winget manifests for a release.
#
#   winget_manifests.sh VERSION AMD64_SHA256 ARM64_SHA256 REPOSITORY RELEASE_DATE OUTDIR
#
# The two digests are of the installers, buttercandy-windows-amd64-setup.exe
# and buttercandy-windows-arm64-setup.exe. REPOSITORY is owner/name on GitHub,
# and the package is owner.buttercandy. The workflow sends the three files to
# microsoft/winget-pkgs, so that
#
#   winget install owner.buttercandy
#
# runs the release's installer for the machine's architecture
# (packaging/windows/buttercandy.iss), silently and for the user alone. The
# copy it leaves keeps itself up to date like any other, and corrects the
# version winget sees as it does (src/update/listing.rs).
#
# winget would take the bare exes too, as a portable package, and until 1.0.4
# that is what was sent. Both times Microsoft's test marked the package as if
# its virus scan had found something (Validation-Defender-Error), when the
# scan had not run: the test machine was already scanning. Its logs show the
# x64 test of a portable package also starting the eighteen or so programs
# of a OneDrive update that lands meanwhile, which puts the scan some nine
# minutes later. Over two days in December 2026 the mark went to 21 of the
# 40 bare-exe packages sent to winget, to 32 of the 129 zipped ones, and to
# none of the 63 with an Inno Setup installer.
set -euo pipefail

usage="usage: winget_manifests.sh VERSION AMD64_SHA256 ARM64_SHA256 REPOSITORY RELEASE_DATE OUTDIR"
version="${1:?$usage}"
amd64="${2:?missing the SHA-256 of the x64 installer}"
arm64="${3:?missing the SHA-256 of the ARM64 installer}"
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

# winget knows how to run an Inno Setup installer silently. The scope and
# the product code are what the installer does and writes: for the user
# alone, under the AppId of buttercandy.iss, by which winget finds the copy
# again. The exes are built against the Visual C++ runtime, which nearly
# every machine has; naming it has winget install it on one that does not.
cat > "$out/$package.installer.yaml" <<EOF
# yaml-language-server: \$schema=https://aka.ms/winget-manifest.installer.$schema.schema.json
PackageIdentifier: $package
PackageVersion: $version
InstallerType: inno
Scope: user
UpgradeBehavior: install
ProductCode: '{D3D44DC2-FEAD-47BA-A931-5E17B79E1ADA}_is1'
ReleaseDate: $date
Installers:
- Architecture: x64
  InstallerUrl: $url/releases/download/$version/buttercandy-windows-amd64-setup.exe
  InstallerSha256: $amd64
  Dependencies:
    PackageDependencies:
    - PackageIdentifier: Microsoft.VCRedist.2015+.x64
- Architecture: arm64
  InstallerUrl: $url/releases/download/$version/buttercandy-windows-arm64-setup.exe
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
