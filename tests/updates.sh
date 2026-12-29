#!/bin/bash
# End-to-end test of searches and updates, in an Arch container that has
# pacman-contrib. Everything comes from a local repository:
#   docker run --rm --network none -v "$PWD/tests:/t:ro" \
#     -v "$PWD/target/x86_64-unknown-linux-musl/release/tuiverse:/usr/local/bin/tuiverse:ro" \
#     <image> bash /t/updates.sh
# It replaces the pacman configuration: never run it on a real system.
set -euo pipefail
[ -f /.dockerenv ] || { echo "container only" >&2; exit 1; }

repo=/srv/repo; mkdir -p $repo; fail=0
check() { if grep -qE -- "$2" <<<"$3"; then echo "ok   $1"; else echo "FAIL $1"; echo "$3" | head -20; fail=1; fi; }
refute() { if grep -qE -- "$2" <<<"$3"; then echo "FAIL $1"; echo "$3" | head -20; fail=1; else echo "ok   $1"; fi; }
make() { # <package> <version> <command> <description>
  local d; d=$(mktemp -d); mkdir -p "$d/usr/bin"
  printf '#!/bin/sh\n' >"$d/usr/bin/$3"; chmod 755 "$d/usr/bin/$3"
  printf 'pkgname = %s\npkgbase = %s\nxdata = pkgtype=pkg\npkgver = %s\npkgdesc = %s\nbuilddate = 1700000000\nsize = 2048\narch = any\n' "$1" "$1" "$2" "$4" >"$d/.PKGINFO"
  (cd "$d" && bsdtar -czf "$repo/$1-$2-any.pkg.tar.gz" .PKGINFO usr)
}
make bottom 1.0-1 btm "Monitor"; make kept 1.0-1 kept "Ignored"; make same 1.0-1 same "Tool for C++"
make other-bin 1.0-1 other "Local"; make tool-git 1.0-1 toolgit "Local"; make gone 1.0-1 gone "Local"
repo-add -q $repo/t.db.tar.gz $repo/{bottom,kept,same}-1*.gz
cat >/etc/pacman.conf <<P
[options]
Architecture = auto
SigLevel = Never
LocalFileSigLevel = Never
DownloadUser = alpm
IgnorePkg = kept
[t]
Server = file://$repo
P
pacman -Sy --disable-sandbox --noconfirm bottom kept same >/dev/null 2>&1
pacman -U --noconfirm $repo/{other-bin,tool-git,gone}-*.gz >/dev/null
sleep 1.1 # pacman compares database dates, in seconds
make bottom 1.10-1 btm "Monitor"; make kept 2.0-1 kept "Ignored"; make lazygit 3.0-1 lazygit "Simple"
repo-add -q $repo/t.db.tar.gz $repo/{bottom-1.10,kept-2,lazygit}*.gz

# Stands in for Paru: answers in the form its source code prints, and records
# how it was called. It cannot prove that the real one behaves the same.
cat >/usr/bin/paru <<'P'
#!/bin/bash
printf '%s|' "$@" >>/tmp/paru.log; echo >>/tmp/paru.log
[ -e /tmp/offline ] && { echo "error: error sending request" >&2; exit 1; }
case $1 in
-Ss) printf 'aur/monitor-x 0.5-1 [+12 ~0.50] [out-of-date: 2025-01-01]\n    Another monitor\n' ;;
-Si) while [ "$1" != -- ]; do shift; done; shift; rc=0
  for p; do case $p in
    other-bin) v=1:0.9-1 ;; tool-git) v=1.0-1 ;;
    *) echo "error: package '$p' was not found" >&2; rc=1; continue ;; esac
    printf 'Repository      : aur\nName            : %s\nVersion         : %s\nDescription     : D\nVotes           : 3\nOut Of Date     : No\n\n' $p $v
  done; exit $rc ;;
esac
P
chmod 755 /usr/bin/paru

useradd -m user; bin=/home/user/.local/bin; mkdir -p $bin
for c in pacman pacman-conf paru checkupdates vercmp fakeroot; do
  printf '#!/bin/sh\ntouch /tmp/executed-%s\n' $c >$bin/$c; chmod 755 $bin/$c
done
chown -R user /home/user; chmod 777 /tmp
run() { runuser -u user -- env -i HOME=/home/user LANG=C PATH="$bin:/usr/local/bin:/usr/bin" tuiverse "$@" 2>&1; }
state() { cat /var/lib/pacman/sync/* | sha256sum; ls -lR /var/lib/pacman | sha256sum; }

before=$(state)
check  "unknown before any check"        'Update +unknown' "$(run info bottom)"
out=$(run updates --all)
check  "update found"                    '^bottom +1\.0-1 +1\.10-1$' "$out"
check  "ignored package is marked"       '^kept +1\.0-1 +2\.0-1 \(held back' "$out"
refute "same version is not an update"   '^same' "$out"
check  "AUR update, with an epoch"       '^other-bin +1\.0-1 +1:0\.9-1$' "$out"
check  "TUIverse itself, unreachable"   "^warning: .*(curl|wget)" "$out"
mine=$(sed '1,/^NAME /d' <<<"$out" | grep -vE '^(kept|other-bin) ' | awk '{print $1, $2, "->", $3}')
theirs=$(runuser -u user -- env PATH=/usr/bin checkupdates --nocolor)
if [ "$mine" = "$theirs" ]; then echo "ok   same answer as checkupdates"; else echo "FAIL checkupdates: $theirs / $mine"; fail=1; fi
check  "status in info"                  'Update +1\.10-1 \(checked' "$(run info bottom)"
check  "verified as up to date"          'Update +none \(checked' "$(run info same)"
check  "VCS package stays unknown"       'Update +unknown' "$(run info tool-git)"
check  "absent from the AUR: unknown"    'Update +unknown' "$(run info gone)"
if [ "$before" = "$(state)" ]; then echo "ok   system databases untouched"; else echo "FAIL system databases changed"; fail=1; fi

out=$(run search monitor)
check  "installed package found"         '^bottom +TUI +1\.10-1 +t +1\.0-1 ' "$out"
check  "AUR package found"               '^monitor-x +0\.5-1 +aur +Another monitor' "$out"
check  "found by its French description" '^lazygit +TUI +3\.0-1 +t ' "$(run search commandes)"
out=$(run search c++)
check  "plus signs are plain text"       '^same ' "$out"
refute "and not a pattern"               '^kept ' "$out"
check  "options cannot be injected"      '^-Ss\|.*\|--\|--noconfirm\|$' "$(run search -- --noconfirm >/dev/null; tail -1 /tmp/paru.log)"

touch /tmp/offline; mv $repo /srv/away
out=$(run updates --all)
check  "network failure is reported"     'warning: pacman: .*Cannot fetch updates' "$out"
check  "and so is the AUR one"           'warning: paru: error: error sending' "$out"
check  "earlier answers are kept"        '^bottom +1\.0-1 +1\.10-1$' "$out"
rm /tmp/offline; mv /srv/away $repo

pacman -Syu --disable-sandbox --noconfirm >/dev/null 2>&1
check  "old answer dropped once updated" 'Update +unknown' "$(run info bottom)"
sleep 1.1; make bottom 1.11-1 btm "Monitor"; repo-add -q $repo/t.db.tar.gz $repo/bottom-1.11*.gz
mv /usr/bin/checkupdates /root/
out=$(run updates --all)
check  "without checkupdates: says so"   'install pacman-contrib' "$out"
check  "and claims nothing"              'Update +unknown' "$(run info bottom)"
mv /root/checkupdates /usr/bin/
touch /home/user/.cache/tuiverse/pacman/db.lck
check  "stale lock is not a problem"     '^bottom +1\.10-1 +1\.11-1$' "$(run updates --all)"
tuiverse updates >/dev/null 2>&1
if [ -e /var/lib/pacman/local/local ]; then echo "FAIL root run wrote into the database"; fail=1; else echo "ok   nothing written as root"; fi
if ls /tmp/executed-* 2>/dev/null; then echo "FAIL a homonym was executed"; fail=1; else echo "ok   homonyms in the PATH are not used"; fi
exit $fail
