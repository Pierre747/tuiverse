#!/bin/bash
# Sends both AUR packages, after showing the changes and asking.
# Needs an AUR account whose SSH key is set up.
# Usage: packaging/aur-push.sh "Version 1.2.3"
set -euo pipefail
cd "$(dirname "$0")/aur"
message=$1
remote=${AUR_REMOTE:-ssh://aur@aur.archlinux.org}
work=$(mktemp -d)
trap 'rm -rf -- "${work:?}"' EXIT
for package in tuiverse-bin tuiverse; do
  if grep -q SKIP "$package/PKGBUILD"; then
    echo "$package: checksums are missing, run packaging/aur.sh first" >&2
    exit 1
  fi
done
for package in tuiverse-bin tuiverse; do
  # The AUR only accepts the branch master. A new package starts empty.
  git -c init.defaultBranch=master clone -q "$remote/$package.git" "$work/$package"
  cp "$package/PKGBUILD" "$package/.SRCINFO" "$work/$package/"
  (
    cd "$work/$package"
    git config user.name Pierre747
    git config user.email 93609658+Pierre747@users.noreply.github.com
    git add PKGBUILD .SRCINFO
    if git diff --cached --quiet; then
      echo "$package: nothing to send"
      exit
    fi
    git --no-pager diff --cached
    read -rp "Send $package to the AUR? [y/N] " answer
    if [ "$answer" = y ]; then
      git commit -qm "$message"
      git push origin HEAD:master
    fi
  )
done
