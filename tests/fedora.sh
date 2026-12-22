#!/bin/bash
# End-to-end test with DNF 4 or 5, in a Fedora container that has sudo,
# createrepo_c, rpm-build and util-linux-script. Everything comes from a local repository:
#   docker run --rm --network none -v "$PWD/tests:/t:ro" \
#     -v "$PWD/target/x86_64-unknown-linux-musl/release/tuiverse:/usr/local/bin/tuiverse:ro" \
#     <image> bash /t/fedora.sh
# It installs and removes packages: never run it on a real system.
. "$(dirname "$0")/common.sh"
echo "$user ALL=(ALL) NOPASSWD: ALL" >/etc/sudoers.d/test

repo=/srv/repo; mkdir -p $repo
make() { # <package> <version> <command> <description> [dependency]
  local d; d=$(mktemp -d)
  cat >"$d/p.spec" <<S
Name: $1
Version: $2
Release: 1
Summary: $4
License: MIT
URL: https://example.org/$1
BuildArch: noarch
AutoReqProv: no
${5:+Requires: $5}
%description
$4
%install
mkdir -p %{buildroot}/usr/bin
printf '#!/bin/sh\necho $2\n' >%{buildroot}/usr/bin/$3
chmod 755 %{buildroot}/usr/bin/$3
%files
/usr/bin/$3
S
  rpmbuild -bb --quiet --define "_topdir $d" "$d/p.spec" >/dev/null 2>&1
  mv "$d"/RPMS/noarch/*.rpm $repo/
}
index() { createrepo_c -q $repo; }
make lazygit 1.0 lazygit "Git interface" helper; make helper 1.0 helper "Library"
make btop 1.0 btop "Monitor"; make plain 1.0 plain "Other"; index
mkdir -p /etc/yum.repos.d /etc/dnf; rm -f /etc/yum.repos.d/* /usr/share/dnf5/repos.d/*
printf '[t]\nname=t\nbaseurl=file://%s\nenabled=1\ngpgcheck=0\n' $repo >/etc/yum.repos.d/t.repo
dnf=$(command -v dnf || command -v dnf5)
"$dnf" -y -q install plain >/dev/null 2>&1
for c in sudo dnf rpm; do mkdir -p "$home/.local/bin"; printf '#!/bin/sh\ntouch /tmp/executed-%s\n' $c >"$home/.local/bin/$c"; chmod 755 "$home/.local/bin/$c"; done
chown -R "$user" "$home"; chmod 1777 /tmp
has() { rpm -q "$1" >/dev/null 2>&1 && rpm -q --qf '%{VERSION}\n' "$1" || true; }

before=$(rpm -qa 2>/dev/null | sort | sha256sum)
out=$(run tuiverse install lazygit --dry-run)
check  "command is shown"                "^Command: /usr/bin/sudo /usr/bin/dnf5? install -- lazygit\$" "$out"
check  "the package and its origin"      '^\+ lazygit 1\.0-1 \(t\)$' "$out"
check  "what is missing is announced"    'not complete' "$out"
out=$(run tuiverse search interface);            check  "search in summaries"            'lazygit .*1\.0-1 +t' "$out"
out=$(run tuiverse install nothing-here --dry-run); check "unknown package"             'Package not found' "$out"
out=$(run tuiverse install 't/laz*' --dry-run);  check  "patterns are refused"           'Not a package name' "$out"
out=$(run tuiverse list --all --json);           check  "installed package is read"      '"name": "plain"' "$out"
check  "from its repository"             '"name": "t"' "$out"
[ "$before" = "$(rpm -qa 2>/dev/null | sort | sha256sum)" ] && echo "ok   nothing changed so far" || { echo "FAIL something changed"; fail=1; }

out=$(tty "tuiverse install lazygit");           done_well "installation succeeds" "$out"
check  "lazygit is there"                '^1\.0$' "$(has lazygit)"
out=$(run tuiverse list);                        check  "and listed"                     'lazygit .*1\.0-1' "$out"
out=$(run tuiverse install lazygit --dry-run);   check  "already installed"              'Already installed' "$out"
out=$(run tuiverse upgrade --dry-run);           check  "nothing to update"              'up to date' "$out"

make lazygit 2.0 lazygit "Git interface" helper; make plain 2.0 plain "Other"; index
out=$(run tuiverse updates --all);               check  "updates are found"              'lazygit.*1\.0-1.*2\.0-1' "$out"
out=$(run tuiverse upgrade --dry-run)
check  "the system is updated"           "^Command: /usr/bin/sudo /usr/bin/dnf5? upgrade --refresh\$" "$out"
check  "with its packages"               '^\* plain 1\.0-1 → 2\.0-1' "$out"
out=$(tty "tuiverse upgrade lazygit");           done_well "one application is updated" "$out"
check  "lazygit is newer"                '^2\.0$' "$(has lazygit)"; check "plain is not" '^1\.0$' "$(has plain)"
out=$(tty "tuiverse upgrade");                   done_well "everything is updated" "$out"
check  "plain is newer"                  '^2\.0$' "$(has plain)"

out=$(run tuiverse remove dnf:helper --dry-run); check  "a needed dependency stays"      'these packages need it: lazygit' "$out"
out=$(tty "tuiverse remove lazygit");            done_well "removal succeeds" "$out"
refute "lazygit is gone"                 '.' "$(has lazygit)"; check "helper is not" '^1\.0$' "$(has helper)"
[ -z "$(ls /tmp/executed-* 2>/dev/null)" ] && echo "ok   no program of the PATH stood in" || { echo "FAIL $(ls /tmp/executed-*)"; fail=1; }
exit $fail
