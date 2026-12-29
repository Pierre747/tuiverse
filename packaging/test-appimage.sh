#!/bin/sh
# Uses the AppImage of target/dist, on any Linux.
# Usage: test-appimage.sh <directory of the packages>
set -eu
dir=$(mktemp -d)
app=$dir/tuiverse
cp "$1/tuiverse-$(uname -m).AppImage" "$app"
printf '#!/bin/sh\necho "image=${APPIMAGE-none} dir=${APPDIR-none} args=$*"\n' >"$dir/shows-env"
chmod 755 "$app" "$dir/shows-env"
export HOME="$dir" PATH="$dir:$PATH"
tuiverse --version
tuiverse doctor
tuiverse add "$dir/shows-env"
# What it starts does not inherit the variables of the AppImage.
tuiverse launch shows-env hello | tee "$dir/out"
grep -qx "image=none dir=none args=hello" "$dir/out"
# It leaves itself out of its list.
tuiverse list --all >"$dir/list"
grep -q shows-env "$dir/list"
if grep "$app" "$dir/list"; then exit 1; fi
# It joins the menu, with an icon that is there.
tuiverse menu
entry=$dir/.local/share/applications/tuiverse.desktop
test -s "$(sed -n 's/^Icon=//p' "$entry")"
tuiverse menu --remove
test ! -e "$entry"
echo "AppImage: everything is as expected"
