#!/bin/bash
# End-to-end test with Flatpak, in a container that has it. Everything comes
# from a local repository; nothing is started, so no sandbox is needed:
#   docker run --rm --network none -v "$PWD/tests:/t:ro" \
#     -v "$PWD/target/x86_64-unknown-linux-musl/release/tuiverse:/usr/local/bin/tuiverse:ro" \
#     <image> bash /t/flatpak.sh
# It installs and removes applications: never run it on a real system.
. "$(dirname "$0")/common.sh"
flatpak remotes --columns=name | xargs -r -n1 flatpak remote-delete --system --force

work=$(mktemp -d); chown "$user" "$work"; arch=$(flatpak --default-arch)
as() { run env -C "$work" "$@"; }
make() { # <kind> <id> <content>
  as rm -rf b; as mkdir -p b/files/bin b/usr/bin b/export
  if [ "$1" = runtime ]; then
    printf '[Runtime]\nname=%s\n' "$2" | as tee b/metadata >/dev/null
    as flatpak build-export --disable-sandbox --runtime repo b 1 >/dev/null
  else
    printf '#!/bin/sh\necho %s\n' "$3" | as tee b/files/bin/run >/dev/null; as chmod 755 b/files/bin/run
    printf '[Application]\nname=%s\nruntime=org.t.Platform/%s/1\nsdk=org.t.Platform/%s/1\ncommand=run\n' "$2" "$arch" "$arch" | as tee b/metadata >/dev/null
    as flatpak build-export --disable-sandbox repo b 1 >/dev/null
  fi
  as flatpak build-update-repo repo >/dev/null
}
make runtime org.t.Platform 1; make app org.t.Lazy one
run flatpak remote-add --user --no-gpg-verify local "$work/repo" >/dev/null
has() { run flatpak list --app --columns=application | grep -x "$1" || true; }

out=$(run tuiverse install flatpak:org.t.Lazy --dry-run)
check  "command is shown"                '^Command: /usr/bin/flatpak install --app -- local org.t.Lazy$' "$out"
out=$(run tuiverse install flatpak:org.t.None --dry-run); check "unknown application"    'not found' "$out"
out=$(run tuiverse install flatpak:--system --dry-run);   check "option refused"         'Not a package name' "$out"
out=$(tty "tuiverse install flatpak:org.t.Lazy");         done_well "installation succeeds" "$out"
check  "it is there"                     'org.t.Lazy' "$(has org.t.Lazy)"
out=$(run tuiverse list --all --json)
check  "its command is attributed"       '"manager": "flatpak"' "$out"; check "to its remote" '"name": "local"' "$out"
out=$(run tuiverse upgrade flatpak:org.t.Lazy --dry-run); check "nothing to update"      'up to date' "$out"
make app org.t.Lazy two
out=$(run tuiverse updates --all);                        check "new build is found"     'org.t.Lazy' "$out"
out=$(tty "tuiverse upgrade flatpak:org.t.Lazy")
check  "update is planned"               'flatpak update --app -- org.t.Lazy$' "$out"; done_well "update succeeds" "$out"
out=$(run tuiverse upgrade flatpak:org.t.Lazy --dry-run); check "nothing left to update" 'up to date' "$out"
mkdir -p "$home/.var/app/org.t.Lazy/data"; touch "$home/.var/app/org.t.Lazy/data/mine"; chown -R "$user" "$home/.var"
out=$(tty "tuiverse remove flatpak:org.t.Lazy");          done_well "removal succeeds" "$out"
refute "it is gone"                      'org.t.Lazy' "$(has org.t.Lazy)"
[ -f "$home/.var/app/org.t.Lazy/data/mine" ] && echo "ok   its data stays" || { echo "FAIL data deleted"; fail=1; }
exit $fail
