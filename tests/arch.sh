#!/bin/bash
# End-to-end test, offline, in an Arch or CachyOS container:
#   docker run --rm --network none -v "$PWD/tests:/t:ro" \
#     -v "$PWD/target/x86_64-unknown-linux-musl/release/tuiverse:/usr/local/bin/tuiverse:ro" \
#     archlinux bash /t/arch.sh
# It replaces the pacman configuration: never run it on a real system.
set -euo pipefail
[ -f /.dockerenv ] || { echo "container only" >&2; exit 1; }

repo=/srv/repo; mkdir -p $repo
fail=0
# check <label> <expected extended regex> <text>
check() { if grep -qE -- "$2" <<<"$3"; then echo "ok   $1"; else echo "FAIL $1"; echo "$3" | head -20; fail=1; fi; }
refute() { if grep -qE -- "$2" <<<"$3"; then echo "FAIL $1"; fail=1; else echo "ok   $1"; fi; }

# make <package> <command> <provides> : its command leaves a trace if ever executed
make() {
  local d; d=$(mktemp -d); mkdir -p "$d/usr/bin"
  printf '#!/bin/sh\ntouch /tmp/executed-%s\n' "$2" >"$d/usr/bin/$2"; chmod 755 "$d/usr/bin/$2"
  { printf 'pkgname = %s\npkgbase = %s\nxdata = pkgtype=pkg\npkgver = 1.0-1\n' "$1" "$1"
    printf 'pkgdesc = evil \033]0;title\007 text\nbuilddate = 1700000000\nsize = 2048\narch = any\n'
    [ -z "$3" ] || echo "provides = $3"; } >"$d/.PKGINFO"
  (cd "$d" && bsdtar -czf "$repo/$1-1.0-1-any.pkg.tar.gz" .PKGINFO usr)
}
make bottom btm ""
make lazygit-git lazygit "lazygit=1.0"
make plain plain-tool ""
repo-add -q $repo/t.db.tar.gz $repo/{bottom,plain}-1*.gz
cat >/etc/pacman.conf <<P
[options]
Architecture = auto
SigLevel = Never
LocalFileSigLevel = Never
[t]
Server = file://$repo
P
pacman -Sy --noconfirm bottom plain >/dev/null
pacman -U --noconfirm $repo/lazygit-git-*.gz >/dev/null

useradd -m user; bin=/home/user/.local/bin; mkdir -p $bin
for c in pacman pacman-conf btm nvim; do
  printf '#!/bin/sh\ntouch /tmp/executed-%s\n' $c >$bin/$c; chmod 755 $bin/$c
done
chown -R user /home/user
run() { runuser -u user -- env -i HOME=/home/user LANG=C PATH="$bin:/usr/local/bin:/usr/bin" tuiverse "$@"; }

out=$(run list)
check  "catalog match with repository"   '^bottom +TUI +confirmed +1\.0-1 +pacman t/bottom$' "$out"
check  "AUR variant through provides"    '^lazygit +TUI +confirmed +1\.0-1 +pacman lazygit-git' "$out"
check  "homonym without package"         "^nvim +TUI +probable +unknown +$bin/nvim$" "$out"
refute "unknown command left out"        '^plain-tool' "$out"
refute "tuiverse does not list itself"   '^tuiverse' "$out"
refute "only looks like a TUI: watch"    '^watch' "$out"
check  "real program: slabtop"           '^slabtop +TUI +confirmed' "$out"
refute "fdisk is not taken for a TUI"    '^fdisk' "$out"

out=$(run info bottom)
check  "shadowed copy is reported"       "hidden by $bin/btm" "$out"
refute "no control character"            "$(printf '[\033\007]')" "$out"

run classify plain-tool tui >/dev/null
check  "manual classification"           '^plain-tool +TUI +manual' "$(run list)"
run classify plain-tool auto >/dev/null
refute "correction cancelled"            '^plain-tool' "$(run list)"
run hide slabtop >/dev/null
refute "hidden application"              '^slabtop' "$(run list)"
check  "hidden shown on demand"          '^slabtop' "$(run list --hidden)"
run unhide slabtop >/dev/null
printf '#!/bin/sh\ntouch /tmp/executed-mine\n' >/home/user/mine; chmod 755 /home/user/mine
run add /home/user/mine >/dev/null
check  "program added by hand"           '^mine +TUI +manual +unknown +/home/user/mine$' "$(run list)"
check  "JSON"                            '"schema": 1' "$(run list --json)"
check  "doctor"                          'pacman \(supported\)' "$(run doctor)"
check  "catalog, installed or not"       '^zellij .*' "$(run catalog)"
check  "with the installed version"      '^bottom +System monitoring +1\.0-1 ' "$(run catalog monitoring)"
check  "known but not installed"         'not installed' "$(run info zellij)"
check  "only in the AUR: says so"        "Paru or Yay is needed" "$(run install bastet --dry-run 2>&1 || true)"
rm -f /usr/bin/git # some images have it: no network here
check  "upstream needs git"              'git is needed' "$(run upstream lazygit 2>&1 || true)"
run draft mine >/tmp/mine.toml
check  "draft of an entry"               '^commands = \["mine"\]$' "$(cat /tmp/mine.toml)"
check  "incomplete draft is refused"     'mine: no category' "$(run check-entry /tmp/mine.toml 2>&1 || true)"
sed -i 's/^categories = .*/categories = ["games"]/; s|^homepage = .*|homepage = "https://example.org"|; s/^en = .*/en = "A game"/' /tmp/mine.toml
check  "completed, it is accepted"       '^mine: valid$' "$(run check-entry /tmp/mine.toml 2>&1 || true)"
check  "already known"                   'Already in the catalog' "$(run draft bottom 2>&1 || true)"
if run info does-not-exist 2>/dev/null; then echo "FAIL exit code"; fail=1; else echo "ok   exit code"; fi
run list | head -1 >/dev/null

if ls /tmp/executed-* 2>/dev/null; then echo "FAIL a discovered program was executed"; fail=1
else echo "ok   nothing discovered was executed"; fi
exit $fail
