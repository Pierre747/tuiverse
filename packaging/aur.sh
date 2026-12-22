#!/bin/bash
# Prepares both AUR packages for a published release: version, checksums and
# .SRCINFO. Needs Arch Linux, pacman-contrib, and not to be root.
# Usage: packaging/aur.sh 1.2.3
set -euo pipefail
cd "$(dirname "$0")/aur"
for package in tuiverse tuiverse-bin; do
  (
    cd "$package"
    sed -i "s/^pkgver=.*/pkgver=$1/; s/^pkgrel=.*/pkgrel=1/" PKGBUILD
    updpkgsums
    makepkg --printsrcinfo >.SRCINFO
  )
done
