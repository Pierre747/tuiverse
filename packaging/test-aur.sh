#!/bin/bash
# Builds and installs both AUR packages from local archives, as root in an Arch
# Linux container that has the repository in /w. Puts the ready-made one in /out.
# Usage: test-aur.sh <version>
set -euo pipefail
pacman -Syu --disable-sandbox --noconfirm --needed base-devel cargo
useradd -m builder
echo 'builder ALL=(ALL) NOPASSWD: ALL' >/etc/sudoers.d/builder
export HOME=/home/builder
for package in tuiverse tuiverse-bin; do
  dir=$HOME/$package
  cp -r "/w/packaging/aur/$package" "$dir"
  grep -qx "pkgver=$1" "$dir/PKGBUILD"
  # makepkg downloads nothing that is already here.
  cp /w/dist/*.tar.gz "$dir/"
  chown -R builder: "$dir"
  (cd "$dir" && runuser -u builder -- makepkg --syncdeps --noconfirm --skipchecksums)
  pacman -U --noconfirm --ask 4 "$dir/$package-$1-1-$(uname -m).pkg.tar.zst"
  if [ "$package" = tuiverse-bin ]; then
    cp "$dir/$package-$1-1-$(uname -m).pkg.tar.zst" "/out/tuiverse-$(uname -m).pkg.tar.zst"
  fi
  pacman -Ql "$package"
  test -s /usr/share/applications/tuiverse.desktop
  test -s /usr/share/icons/hicolor/scalable/apps/tuiverse.svg
  test -s /usr/share/icons/hicolor/256x256/apps/tuiverse.png
  tuiverse --version
  # It leaves itself out of its list: ask a copy.
  cp /usr/bin/tuiverse /tmp/copy
  /tmp/copy info tuiverse | grep "$package (pacman)"
done
