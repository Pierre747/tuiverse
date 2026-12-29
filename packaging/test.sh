#!/bin/bash
# Installs, uses and removes a package of target/dist, as root in a container.
# Usage: test.sh <directory of the packages>
set -euo pipefail
cd "$1"
arch=$(uname -m)
if command -v dpkg >/dev/null; then
  # As the README says.
  apt-get install -y "./tuiverse-$arch.deb"
  files() { dpkg -L tuiverse; }
  origin=apt
  remove() { dpkg -r tuiverse; }
else
  # As the README says. `rpm` alone refuses a package without a signature.
  dnf -y install --disablerepo='*' "./tuiverse-$arch.rpm"
  files() { rpm -ql tuiverse; }
  origin=dnf
  remove() { rpm -e tuiverse; }
fi
files | grep -x /usr/bin/tuiverse
files | grep THIRD-PARTY.md
files | grep -x /usr/share/applications/tuiverse.desktop
files | grep -x /usr/share/icons/hicolor/scalable/apps/tuiverse.svg
files | grep -x /usr/share/icons/hicolor/256x256/apps/tuiverse.png
tuiverse --version
tuiverse doctor
# It leaves itself out of its list: ask a copy where the package comes from.
cp /usr/bin/tuiverse /tmp/copy
/tmp/copy info tuiverse | tee /tmp/info
grep -q "tuiverse ($origin)" /tmp/info
remove
test ! -e /usr/bin/tuiverse
