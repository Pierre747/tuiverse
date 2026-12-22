#!/bin/bash
# End-to-end test with Homebrew, in a container that has it, such as
# ghcr.io/homebrew/brew. Formulae come from a local tap:
#   docker run --rm -u root -v "$PWD/tests:/t:ro" \
#     -v "$PWD/target/x86_64-unknown-linux-musl/release/tuiverse:/usr/local/bin/tuiverse:ro" \
#     <image> bash /t/brew.sh
# It installs and removes programs: never run it on a real system.
prefix=/home/linuxbrew/.linuxbrew
user=$(stat -c %U $prefix)
. "$(dirname "$0")/common.sh"
path="$prefix/bin:/usr/local/bin:/usr/bin:/bin"
keep+=(HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1)

tap=$(run brew --repository)/Library/Taps/me/homebrew-t
rm -rf $prefix/Cellar/{lazygit,helper} $prefix/{bin,opt,var/homebrew/linked}/{lazygit,helper} "$tap"
run mkdir -p "$tap/Formula" /tmp/src
make() { # <formula> <version> <description> [line]
  local f=/tmp/src/$1-$2; printf '#!/bin/sh\necho %s\n' "$2" >"$f"; chmod 755 "$f"
  cat >"$tap/Formula/$1.rb" <<R
class ${1^} < Formula
  desc "$3"
  homepage "https://example.org/$1"
  url "file://$f"
  version "$2"
  sha256 "$(sha256sum "$f" | cut -d' ' -f1)"
  license "MIT"
  ${4-}
  def install
    bin.install "$1-$2" => "$1"
  end
end
R
  chown "$user" "$tap/Formula/$1.rb"
}
make helper 1.0 "Small helper"; make lazygit 1.0 "Git interface" 'depends_on "me/t/helper"'
run git -C "$tap" init -q; run git -C "$tap" add -A
run git -C "$tap" -c user.name=t -c user.email=t@example.org commit -qm x
# Recent versions only load taps the user chose to trust.
run brew trust me/t >/dev/null

out=$(run tuiverse install brew:me/t/lazygit --dry-run)
check  "command is shown"                'bin/brew install --formula -- me/t/lazygit$' "$out"
check  "the formula and its tap"         '^\+ me/t/lazygit 1\.0 \(me/t\)$' "$out"; check "its dependency" '^\+ (me/t/)?helper' "$out"
out=$(run tuiverse install 'brew:--force' --dry-run); check "option refused"            'Not a package name' "$out"
out=$(HOME=/root PATH=$path tuiverse install brew:me/t/lazygit --dry-run 2>&1 || true); check "root is refused" 'as root|Not a package name' "$out"
out=$(tty "tuiverse install brew:me/t/lazygit");      done_well "installation succeeds" "$out"
out=$(run tuiverse list);                             check  "it is listed"              'lazygit .*1\.0' "$out"
out=$(run tuiverse install brew:me/t/lazygit --dry-run); check "already installed"      'Already installed' "$out"
out=$(run tuiverse remove brew:helper --dry-run);     check  "a needed dependency stays" 'these packages need it: lazygit' "$out"
make lazygit 2.0 "Git interface" 'depends_on "me/t/helper"'
out=$(run tuiverse updates --all);                    check  "update is found"           'lazygit.*1\.0.*2\.0' "$out"
out=$(tty "tuiverse upgrade lazygit")
check  "update is planned"               '^\* lazygit 1\.0 → 2\.0' "$out"; done_well "update succeeds" "$out"
out=$(run tuiverse upgrade lazygit --dry-run);        check  "nothing left to update"    'up to date' "$out"
out=$(tty "tuiverse remove lazygit");                 done_well "removal succeeds" "$out"
[ ! -e $prefix/bin/lazygit ] && [ -e $prefix/bin/helper ] && echo "ok   only lazygit is gone" || { echo "FAIL removal"; fail=1; }
exit $fail
