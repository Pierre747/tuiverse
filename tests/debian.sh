#!/bin/bash
# End-to-end test with APT, in a Debian or Ubuntu container that has sudo.
# Everything comes from a local repository:
#   docker run --rm --network none -v "$PWD/tests:/t:ro" \
#     -v "$PWD/target/x86_64-unknown-linux-musl/release/tuiverse:/usr/local/bin/tuiverse:ro" \
#     <image> bash /t/debian.sh
# It installs and removes packages: never run it on a real system.
. "$(dirname "$0")/common.sh"
echo "$user ALL=(ALL) NOPASSWD: ALL" >/etc/sudoers.d/test

repo=/srv/repo; mkdir -p $repo/dists/t/main/ $repo/pool
arch=$(dpkg --print-architecture)
make() { # <package> <version> <command> <description> [dependency]
  local d; d=$(mktemp -d); chmod 755 "$d"; mkdir -p "$d/DEBIAN" "$d/usr/bin"
  printf '#!/bin/sh\necho %s\n' "$2" >"$d/usr/bin/$3"; chmod 755 "$d/usr/bin/$3"
  printf 'Package: %s\nVersion: %s\nArchitecture: %s\nMaintainer: T <t@example.org>\nHomepage: https://example.org/%s\nInstalled-Size: 12\nDescription: %s\n Longer text.\n' "$1" "$2" "$arch" "$1" "$4" >"$d/DEBIAN/control"
  [ -z "${5-}" ] || echo "Depends: $5" >>"$d/DEBIAN/control"
  dpkg-deb -b "$d" "$repo/pool/$1_$2.deb" >/dev/null
}
index() {
  mkdir -p $repo/dists/t/main/binary-"$arch"
  (cd $repo && for f in pool/*.deb; do
     dpkg-deb -f "$f"; printf 'Filename: %s\nSize: %s\nSHA256: %s\n\n' "$f" "$(stat -c %s "$f")" "$(sha256sum "$f" | cut -d' ' -f1)"
   done >dists/t/main/binary-"$arch"/Packages
   cd dists/t && { printf 'Suite: t\nCodename: t\nComponents: main\nArchitectures: %s\nDate: %s\nSHA256:\n' "$arch" "$(date -Ru)"
     for f in main/binary-"$arch"/Packages; do printf ' %s %s %s\n' "$(sha256sum "$f" | cut -d' ' -f1)" "$(stat -c %s "$f")" "$f"; done; } >Release)
}
make lazygit 1.0-1 lazygit "Git interface" helper; make helper 1.0-1 helper "Library"
make btop 1.0-1 btop "Monitor c++"; make plain 1.0-1 plain "Other"; make held 1.0-1 held "Kept"
index
rm -f /etc/apt/sources.list; rm -f /etc/apt/sources.list.d/*
echo "deb [trusted=yes] file:$repo t main" >/etc/apt/sources.list
apt-get update -qq; apt-get install -qq -y plain held >/dev/null; apt-mark hold held >/dev/null
make file 1.0-1 fromfile "Local file"; dpkg -i $repo/pool/file_1.0-1.deb >/dev/null; rm $repo/pool/file_1.0-1.deb
for c in sudo apt-get; do mkdir -p "$home/.local/bin"; printf '#!/bin/sh\ntouch /tmp/executed-%s\n' $c >"$home/.local/bin/$c"; chmod 755 "$home/.local/bin/$c"; done
chown -R "$user" "$home"; chmod 1777 /tmp
state() { sha256sum /var/lib/dpkg/status; find /var/lib/apt/lists -name "*_*" -exec sha256sum {} + | sha256sum; }
has() { dpkg-query -W -f '${db:Status-Abbrev}${Version}\n' "$1" 2>&1 || true; }

before=$(state)
out=$(run tuiverse doctor);                      check  "apt is supported"              'apt +\(supported\)' "$out"
out=$(run tuiverse install lazygit --dry-run)
check  "command is shown"                '^Command: /usr/bin/sudo /usr/bin/apt-get install -- lazygit$' "$out"
check  "the package and its origin"      '^\+ lazygit 1\.0-1 \(main\)$' "$out"
check  "its dependency"                  '^\+ helper 1\.0-1' "$out"
out=$(run tuiverse search 'c++');                check  "regular expressions are text"  'btop .*1\.0-1 +main' "$out"
out=$(run tuiverse install nothing-here --dry-run); check "unknown package"            'Package not found' "$out"
out=$(run tuiverse install apt:plain- --dry-run); check "removal in disguise is refused" 'Package not found|Not a package name' "$out"
out=$(run tuiverse install main/btop- --dry-run); check "with a repository too"         'Not a package name' "$out"
out=$(run tuiverse install 'main/b.op' --dry-run); check "patterns are not names"        'not found' "$out"
out=$(run tuiverse info /usr/bin/plain; run tuiverse list --all --json)
check  "installed package is read"       '"name": "plain"' "$out"
check  "from its repository"             '"main"' "$out"
check  "a local file is foreign"         '"kind": "foreign"' "$out"
[ "$before" = "$(state)" ] && echo "ok   nothing changed so far" || { echo "FAIL something changed"; fail=1; }

out=$(tty "tuiverse install lazygit");           done_well "installation succeeds" "$out"
check  "lazygit is there"                '^ii 1\.0-1$' "$(has lazygit)"
out=$(run tuiverse list);                        check  "and listed"                     'lazygit .*1\.0-1' "$out"
out=$(run tuiverse install lazygit --dry-run);   check  "already installed"              'Already installed' "$out"
out=$(run tuiverse upgrade --dry-run);           check  "nothing to update"              'up to date' "$out"

make lazygit 2.0-1 lazygit "Git interface" helper; make plain 2.0-1 plain "Other"; make held 2.0-1 held "Kept"; index
before=$(state)
out=$(run tuiverse updates --all);               check  "updates without refreshing the system" 'lazygit.*1\.0-1.*2\.0-1' "$out"
check  "held package is marked"          'held.*2\.0-1.*held back' "$out"
[ "$before" = "$(state)" ] && echo "ok   the lists of the system are untouched" || { echo "FAIL lists changed"; fail=1; }
out=$(run tuiverse upgrade --dry-run)
check  "lists are refreshed first"       '^Command: /usr/bin/sudo /usr/bin/apt-get update$' "$out"
check  "then the system is updated"      '^Command: /usr/bin/sudo /usr/bin/apt-get upgrade --with-new-pkgs$' "$out"
check  "with what is known already"      '^\* plain 1\.0-1 → 2\.0-1' "$out"
refute "without the held package"        '^\* held' "$out"
out=$(run tuiverse upgrade held --dry-run);      check  "held package alone"             'Kept at its version' "$out"
out=$(tty "tuiverse upgrade lazygit");           done_well "one application is updated" "$out"
check  "lazygit is newer"                '^ii 2\.0-1$' "$(has lazygit)"; check "plain is not" '^ii 1\.0-1$' "$(has plain)"
out=$(tty "tuiverse upgrade");                   done_well "everything is updated" "$out"
check  "plain is newer"                  '^ii 2\.0-1$' "$(has plain)"; check "held is not" '^hi 1\.0-1$' "$(has held)"

out=$(run tuiverse remove apt:helper --dry-run); check  "a needed dependency stays"      'these packages need it: lazygit' "$out"
out=$(run tuiverse remove lazygit --unneeded --dry-run); check "unneeded dependencies on demand" '^- helper 1\.0-1' "$out"
out=$(tty "tuiverse remove lazygit");            done_well "removal succeeds" "$out"
refute "lazygit is gone"                 '^ii' "$(has lazygit)"; check "helper is not" '^ii' "$(has helper)"
out=$(run tuiverse log);                         check  "both steps are logged"          'apt-get update' "$out"

# A list exported on Arch, translated by the catalog.
printf 'version = 1\n[[applications]]\nid = "btop"\nmanager = "pacman"\npackage = "btop"\n' >/tmp/list.toml
out=$(run tuiverse import /tmp/list.toml --dry-run); check "list of another system"     'apt-get install -- btop$' "$out"
[ -z "$(ls /tmp/executed-* 2>/dev/null)" ] && echo "ok   no program of the PATH stood in" || { echo "FAIL $(ls /tmp/executed-*)"; fail=1; }
exit $fail
