#!/bin/bash
# End-to-end test of operations, in an Arch container that has pacman-contrib
# and sudo. Everything comes from a local repository:
#   docker run --rm --network none -v "$PWD/tests:/t:ro" \
#     -v "$PWD/target/x86_64-unknown-linux-musl/release/tuiverse:/usr/local/bin/tuiverse:ro" \
#     <image> bash /t/operations.sh
# It installs and removes packages: never run it on a real system.
set -euo pipefail
[ -f /.dockerenv ] || { echo "container only" >&2; exit 1; }

repo=/srv/repo; mkdir -p $repo; fail=0
check() { if grep -qE -- "$2" <<<"$3"; then echo "ok   $1"; else echo "FAIL $1"; echo "$3" | head -20; fail=1; fi; }
refute() { if grep -qE -- "$2" <<<"$3"; then echo "FAIL $1"; echo "$3" | head -20; fail=1; else echo "ok   $1"; fi; }
make() { # <package> <version> <command> <description> [dependency]
  local d; d=$(mktemp -d); mkdir -p "$d/usr/bin"
  printf '#!/bin/sh\n' >"$d/usr/bin/$3"; chmod 755 "$d/usr/bin/$3"
  printf 'pkgname = %s\npkgbase = %s\nxdata = pkgtype=pkg\npkgver = %s\npkgdesc = %s\nbuilddate = 1700000000\nsize = 2048\narch = any\n' "$1" "$1" "$2" "$4" >"$d/.PKGINFO"
  [ -z "${5-}" ] || echo "depend = $5" >>"$d/.PKGINFO"
  (cd "$d" && bsdtar -czf "$repo/$1-$2-any.pkg.tar.gz" .PKGINFO usr)
}
make lazygit 1.0-1 lazygit "Git" helper; make helper 1.0-1 helper "Library"; make bottom 1.0-1 btm "Monitor"
make plain 1.0-1 plain "Other"; make extra-x 1.0-1 extrax "Local"
repo-add -q $repo/t.db.tar.gz $repo/{lazygit,helper,bottom,plain}-1*.gz
cat >/etc/pacman.conf <<P
[options]
Architecture = auto
SigLevel = Never
LocalFileSigLevel = Never
DisableSandbox
[t]
Server = file://$repo
P
pacman -Sy --noconfirm plain >/dev/null 2>&1
useradd -m user; echo 'user ALL=(ALL) NOPASSWD: ALL' >/etc/sudoers.d/user
bin=/home/user/.local/bin; mkdir -p $bin
for c in sudo pacman; do printf '#!/bin/sh\ntouch /tmp/executed-%s\n' $c >$bin/$c; chmod 755 $bin/$c; done
chown -R user /home/user; chmod 777 /tmp

# Stands in for Paru: it builds nothing and installs a prepared package.
cat >/usr/bin/paru <<P
#!/bin/bash
printf '%s|' "\$@" >>/tmp/paru.log; echo >>/tmp/paru.log
case \$1 in
-Si) printf 'Repository      : aur\nName            : extra-x\nVersion         : 1.0-1\nDescription     : D\n\n' ;;
-S) exec /usr/bin/sudo /usr/bin/pacman -U --noconfirm $repo/extra-x-1.0-1-any.pkg.tar.gz ;;
esac
P
chmod 755 /usr/bin/paru

run() { runuser -u user -- env -i HOME=/home/user LANG=C TERM=xterm PATH="$bin:/usr/local/bin:/usr/bin" "$@" 2>&1 || true; }
# On a terminal, answering the questions one after the other.
tty() { # <answers> <command>
  (for a in $1; do sleep 1; echo "$a"; done; sleep 1) | run script -qec "$2" /dev/null | tr -d '\r' || true
}
state() { ls -l /var/lib/pacman/local | sha256sum; cat /var/lib/pacman/sync/* | sha256sum; }
has() { pacman -Q "$1" 2>&1 || true; }

before=$(state)
out=$(run tuiverse install lazygit --dry-run)
check  "command is shown"                '^Command: /usr/bin/sudo /usr/bin/pacman -S -- t/lazygit$' "$out"
check  "with its dependencies"           '^\+ helper 1\.0-1 \(t\)$' "$out"
check  "plan as JSON"                    '"repository": "t"' "$(run tuiverse install lazygit --dry-run --json)"
check  "no terminal, no operation"       'needs a terminal' "$(run tuiverse install lazygit </dev/null)"
check  "refusing changes nothing"        'nothing was changed' "$(tty n 'tuiverse install lazygit')"
check  "options are not package names"   'Not a package name' "$(run tuiverse install t/--noconfirm --dry-run)"
check  "nor are shell characters"        'Not a package name' "$(run tuiverse install 't/a;id' --dry-run)"
check  "unknown package"                 'target not found' "$(run tuiverse install t/nothing --dry-run)"
check  "unknown name"                    'Package not found' "$(run tuiverse install nothing --dry-run)"
if [ "$before" = "$(state)" ]; then echo "ok   nothing changed so far"; else echo "FAIL system changed"; fail=1; fi

check  "refused in pacman: a failure"    'did not succeed' "$(tty 'y n' 'tuiverse install lazygit')"
check  "and not installed"               'was not found' "$(has lazygit)"
tty 'y y' 'tuiverse install lazygit' >/dev/null
check  "installed"                       '^lazygit 1' "$(has lazygit)"
check  "and in the inventory"            '^lazygit ' "$(run tuiverse list)"
check  "twice makes no sense"            'Already installed: lazygit 1\.0-1' "$(run tuiverse install lazygit --dry-run)"
check  "needed by another"               'Refused .*' "$(run tuiverse remove helper --dry-run)"

touch /var/lib/pacman/db.lck
check  "locked database"                 'Lock: /var/lib/pacman/db\.lck' "$(run tuiverse remove lazygit --dry-run)"
rm /var/lib/pacman/db.lck

sleep 1.1; make plain 2.0-1 plain "Other"; repo-add -q $repo/t.db.tar.gz $repo/plain-2*.gz
before=$(state)
out=$(run tuiverse upgrade --no-aur --dry-run)
check  "update is announced"             '^\* plain 1\.0-1 → 2\.0-1 \(t\)$' "$out"
check  "system without the AUR"          '^Command: /usr/bin/sudo /usr/bin/pacman -Syu$' "$out"
if [ "$before" = "$(state)" ]; then echo "ok   system databases untouched"; else echo "FAIL databases changed"; fail=1; fi
pacman -Sy >/dev/null 2>&1 # what TUIverse never does: leaves updates waiting
out=$(run tuiverse install bottom --dry-run)
check  "never a partial update"          'pacman -Syu -- t/bottom$' "$out"
check  "all of it is listed"             '^\* plain 1\.0-1 → 2\.0-1 \(t\)$' "$out"
tty 'y y' 'tuiverse install bottom' >/dev/null
check  "installed along"                 '^bottom 1' "$(has bottom)"
check  "with the update"                 '^plain 2' "$(has plain)"
check  "nothing left to do"              'up to date' "$(run tuiverse upgrade --no-aur --dry-run)"
sleep 1.1; make plain 3.0-1 plain "Other"; repo-add -q $repo/t.db.tar.gz $repo/plain-3*.gz
tty 'y y' 'tuiverse upgrade --no-aur' >/dev/null
check  "system updated"                  '^plain 3' "$(has plain)"

sleep 1.1; make plain 4.0-1 plain "Other"; repo-add -q $repo/t.db.tar.gz $repo/plain-4*.gz; mv $repo /srv/away
check  "network failure is announced"    'may be incomplete: .*Cannot fetch' "$(run tuiverse upgrade --no-aur --dry-run)"
check  "and the operation fails"         'did not succeed' "$(tty 'y y' 'tuiverse upgrade --no-aur')"
check  "inventory still right"           'Version +3\.0-1' "$(run tuiverse info plain)"
mv /srv/away $repo

out=$(run tuiverse install aur/extra-x --dry-run)
check  "AUR: the tool is not run as root" '^Command: /usr/bin/paru -S -- aur/extra-x$' "$out"
check  "and the warning is shown"        'written by users' "$out"
tty 'y' 'tuiverse install aur/extra-x' >/dev/null
check  "AUR package installed"           '^extra-x 1' "$(has extra-x)"
check  "its provenance is imposed"       '^-S\|--\|aur/extra-x\|$' "$(tail -1 /tmp/paru.log)"
check  "never built as root"             'not built as root' "$(tuiverse install aur/extra-x --dry-run 2>&1 || true)"

echo keep >/home/user/.config-lazygit
out=$(run tuiverse remove lazygit --unneeded --dry-run)
check  "unneeded dependencies on demand" '^- helper ' "$out"
refute "not by default"                  '^- helper ' "$(run tuiverse remove lazygit --dry-run)"
tty 'y y' 'tuiverse remove btm' >/dev/null
check  "removed by its command name"     'was not found' "$(has bottom)"
tty 'y y' 'tuiverse remove lazygit' >/dev/null
check  "removed"                         'was not found' "$(has lazygit)"
check  "its dependency stays"            '^helper 1' "$(has helper)"
refute "gone from the inventory"         '^lazygit ' "$(run tuiverse list)"
out=$(run tuiverse log)
check  "successes are written down"      'done  /usr/bin/sudo /usr/bin/pacman -R -- lazygit$' "$out"
check  "and failures"                    'failed \(1\)  /usr/bin/sudo /usr/bin/pacman -Syu$' "$out"
tty 'y y' 'tuiverse remove extra-x' >/dev/null
{ echo 'version = 1'
  for l in 'lazygit pacman' 'bottom pacman' 'plain pacman' 'extra-x pacman' 'ghost pacman' 'fd apt'; do
    read -r p m <<<"$l"
    printf '[[applications]]\nid = "%s"\nmanager = "%s"\npackage = "%s"\nfavorite = true\ncollections = ["work"]\n' $p $m $p
  done; } >/tmp/sel.toml
chmod 644 /tmp/sel.toml
out=$(run tuiverse import /tmp/sel.toml --dry-run)
check  "import: only what is missing"    '^Command: /usr/bin/sudo /usr/bin/pacman -S -- t/bottom t/lazygit$' "$out"
check  "the AUR apart"                   '^Command: /usr/bin/paru -S -- aur/extra-x$' "$out"
check  "the rest is announced"           'fd \(apt\), ghost' "$out"
check  "refused: nothing changes"        'Cancelled' "$(tty 'n' 'tuiverse import /tmp/sel.toml')"
refute "not even favorites"              'lazygit' "$(cat /home/user/.local/share/tuiverse/library.toml 2>/dev/null || true)"
tty 'y y y' 'tuiverse import /tmp/sel.toml' >/dev/null
check  "all installed"                   '^extra-x 1.*bottom 1.*lazygit 1' "$(echo $(has extra-x) $(has bottom) $(has lazygit))"
check  "and in the collection"           '^lazygit ' "$(run tuiverse list --collection work)"
run tuiverse export --collection work >/tmp/out.toml
chmod 644 /tmp/out.toml
check  "again: nothing to do"            'already installed' "$(run tuiverse import /tmp/out.toml)"
check  "export"                          '^package = "lazygit"$' "$(cat /tmp/out.toml)"
if ls /tmp/executed-* 2>/dev/null; then echo "FAIL a homonym was executed"; fail=1; else echo "ok   homonyms in the PATH are not used"; fi
mv /usr/bin/sudo /root/
check  "without sudo: says so"           'sudo or doas is needed' "$(run tuiverse remove plain --dry-run)"
exit $fail
