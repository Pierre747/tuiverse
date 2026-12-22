#!/bin/bash
# Installs, uses and removes a package of target/dist, as root in a container.
# Usage: test.sh <directory of the packages>
set -euo pipefail
cd "$1"
arch=$(uname -m)
if command -v dpkg >/dev/null; then
  dpkg -i tuiverse_*_"$(dpkg --print-architecture)".deb
  files() { dpkg -L tuiverse; }
  origin=apt
  remove() { dpkg -r tuiverse; }
else
  # As the README says. `rpm` alone refuses a package without a signature.
  dnf -y install --disablerepo='*' ./tuiverse-*."$arch".rpm
  files() { rpm -ql tuiverse; }
  origin=dnf
  remove() { rpm -e tuiverse; }
fi
files | grep -x /usr/bin/tuiverse
files | grep THIRD-PARTY.md
tuiverse --version
tuiverse doctor
# It leaves itself out of its list: ask a copy where the package comes from.
cp /usr/bin/tuiverse /tmp/copy
/tmp/copy info tuiverse | tee /tmp/info
grep -q "tuiverse ($origin)" /tmp/info
remove
test ! -e /usr/bin/tuiverse
