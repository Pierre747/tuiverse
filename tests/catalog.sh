#!/bin/bash
# Checks that packages named by the catalog exist and ship its commands, on the
# network, in an Arch container:
#   python3 tests/catalog.py > claims.tsv
#   docker run --rm -v "$PWD/tests:/t:ro" -v "$PWD/claims.tsv:/claims.tsv:ro" \
#     archlinux bash /t/catalog.sh
# Files are read from the package lists: nothing is installed or executed.
set -euo pipefail
pacman -Fy --disable-sandbox >/dev/null
pacman -Sy --disable-sandbox >/dev/null
fail=0
bad() { echo "FAIL $1"; fail=1; }
grep -P '^pacman\t' /claims.tsv >/tmp/claims || { echo "nothing to check"; exit 0; }
cut -f2 /tmp/claims | sort -u >/tmp/names
# `-Sl` for exact names: `-Si` also accepts a name that is only provided.
pacman -Slq | sort -u | comm -12 - /tmp/names >/tmp/repo
comm -23 /tmp/names /tmp/repo >/tmp/aur
[ ! -s /tmp/repo ] || xargs -d '\n' pacman -Fl -- </tmp/repo >/tmp/files
# The AUR only publishes names: its commands cannot be checked here.
if [ -s /tmp/aur ]; then
  sed 's/^/arg[]=/' /tmp/aur | while read -r a; do printf 'data-urlencode = "%s"\n' "$a"; done |
    curl -sSfG --max-time 30 -K - https://aur.archlinux.org/rpc/v5/info >/tmp/answer
fi
while IFS=$'\t' read -r _ name commands entry; do
  if grep -qxF -- "$name" /tmp/repo; then
    # Distributions sometimes rename a command: one is enough, others are noted.
    missing=(); shipped=0
    for c in ${commands//,/ }; do
      if grep -qxF -e "$name usr/bin/$c" -e "$name usr/sbin/$c" /tmp/files; then shipped=1; else missing+=("$c"); fi
    done
    if [ $shipped = 0 ]; then bad "$entry: $name ships none of its commands: $commands"
    elif [ ${#missing[@]} != 0 ]; then echo "note $entry: $name does not ship ${missing[*]}"; fi
  else
    grep -qF "\"Name\":\"$name\"" /tmp/answer || bad "$entry: no package $name in the repositories or the AUR"
  fi
done </tmp/claims
echo "checked: $(wc -l </tmp/repo) from the repositories, $(wc -l </tmp/aur) from the AUR"
exit $fail
