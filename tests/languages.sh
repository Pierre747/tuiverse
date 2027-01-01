#!/bin/bash
# End-to-end test of the managers one user installs programs with: cargo, pipx,
# uv, npm and go, the real ones. Needs the network, and an image that has them:
#   docker run --rm -v "$PWD/tests:/t:ro" \
#     -v "$PWD/target/x86_64-unknown-linux-musl/release/tuiverse:/usr/local/bin/tuiverse:ro" \
#     <image> bash /t/languages.sh [cargo] [python] [npm] [go]
# It installs and removes programs: never run it on a real system.
. "$(dirname "$0")/common.sh"

path="$home/.local/bin:$home/.cargo/bin:$home/go/bin:$home/.npm-global/bin:/usr/local/bin:/usr/bin"
keep+=("npm_config_prefix=$home/.npm-global")

# <manager> <old install> <package> <command> <plan of update> <plan of removal>
cycle() {
  local m=$1 p=$2 c=$3 out
  out=$(run tuiverse info "$c"); check "$m: installed program is attributed" "$p.*\($m|Package.*$m.*$p|$m.*$p" "$out"
  out=$(run tuiverse updates --all --json); check "$m: update is found" "\"$p\"" "$(tr -d '\n ' <<<"$out" | grep -oE "\"available\":\"[^\"]+\"[^{}]*\"name\":\"$p\"" || true)"
  out=$(run tuiverse upgrade "$m:$p" --dry-run); check "$m: update is planned" "$4" "$out"
  check "$m: versions are announced" "^\* $p .+ → .+" "$out"
  out=$(tty "tuiverse upgrade $m:$p"); check "$m: update runs" "$4" "$out"; done_well "$m: update succeeds" "$out"
  out=$(run tuiverse upgrade "$m:$p" --dry-run); check "$m: nothing left to update" "up to date" "$out"
  out=$(run tuiverse remove "$m:$p" --dry-run); check "$m: removal is planned" "$5" "$out"
  out=$(tty "tuiverse remove $m:$p"); done_well "$m: removal succeeds" "$out"
  out=$(run tuiverse info "$c"); check "$m: program is gone" "Not found|No such|not installed" "$out"
  out=$(run tuiverse remove "$m:$p" --dry-run); check "$m: absent package" "Not installed" "$out"
}
install() { # <manager> <package> <plan>
  local out; out=$(run tuiverse install "$1:$2" --dry-run); check "$1: installation is planned" "$3" "$out"
  check "$1: open registry is explained" "Anyone can publish" "$out"
  out=$(tty "tuiverse install $1:$2"); done_well "$1: installation succeeds" "$out"
  out=$(run tuiverse install "$1:$2" --dry-run); check "$1: already installed" "Already installed" "$out"
}

t_cargo() {
  run cargo install -q --locked hexyl@0.15.0 --no-default-features >/dev/null
  cycle cargo hexyl hexyl 'cargo install --locked --no-default-features -- hexyl$' 'cargo uninstall -- hexyl$'
  install cargo hexyl 'cargo install --locked -- hexyl$'
  out=$(run tuiverse search --json hexyl); check "cargo: search" '"manager": "cargo"' "$out"
  out=$(run tuiverse upgrade --manager cargo --dry-run); check "cargo: one at a time" "one package at a time" "$out"
  out=$(run tuiverse install 'cargo:--git=x' --dry-run); check "cargo: option refused" "Not a package name" "$out"
}
t_python() {
  run pipx install -q pycowsay==0.0.0.1 >/dev/null; run pipx runpip pycowsay --version >/dev/null
  out=$(run tuiverse info pycowsay); check "pipx: attributed" "pycowsay" "$out"
  out=$(run tuiverse upgrade pipx:pycowsay --dry-run); check "pipx: pinned version is kept" "Kept at its version" "$out"
  out=$(tty "tuiverse remove pipx:pycowsay"); done_well "pipx: removal succeeds" "$out"
  install pipx pycowsay 'pipx install -- pycowsay$'
  # An old version, wanted without a limit.
  run uv tool install -q 'cowsay==5.0' >/dev/null
  out=$(run tuiverse upgrade uv:cowsay --dry-run); check "uv: pinned version is kept" "Kept at its version" "$out"
  sed -i 's/, specifier = "==5.0"//' /home/user/.local/share/uv/tools/cowsay/uv-receipt.toml
  cycle uv cowsay cowsay 'uv tool upgrade -- cowsay$' 'uv tool uninstall -- cowsay$'
  install uv cowsay 'uv tool install -- cowsay$'
  # npm has another program of this name.
  run uv tool uninstall -q cowsay >/dev/null
  # An optional part of its package, and a word to open it.
  for m in uv pipx; do
    out=$(run tuiverse install "$m:qbit-ops" --dry-run); check "$m: optional part" 'install -- qbit-ops\[tui\]$' "$out"
    out=$(tty "tuiverse install $m:qbit-ops"); done_well "$m: installation succeeds" "$out"
    out=$(run tuiverse install "$m:qbit-ops" --dry-run); check "$m: already installed" "Already installed" "$out"
    out=$(run tuiverse info qbit-ops); check "$m: attributed" "$m" "$out"
    out=$(run script -qec "stty rows 40 cols 120; timeout 8 tuiverse launch qbit-ops" /dev/null </dev/null); check "$m: opens in full screen" $'\e\\[\\?1049h' "$out"
    out=$(tty "tuiverse remove $m:qbit-ops"); done_well "$m: removal succeeds" "$out"
    out=$(run tuiverse info qbit-ops); refute "$m: program is gone" "$m.*installed|share/" "$out"
  done
}
t_npm() {
  run npm install -g --silent cowsay@1.4.0 >/dev/null
  cycle npm cowsay cowsay 'npm install --global -- cowsay@latest$' 'npm uninstall --global -- cowsay$'
  install npm cowsay 'npm install --global -- cowsay$'
  out=$(run env npm_config_prefix=/usr tuiverse install npm:nodemon --dry-run); check "npm: system directory refused" "never changes as root" "$out"
  out=$(run tuiverse install npm:./x --dry-run); check "npm: path refused" "Not a package name" "$out"
  out=$(run tuiverse install npm:this-package-does-not-exist-tuiverse --dry-run); check "npm: unknown package" "tuiverse: not found" "$out"
}
t_go() {
  run env GOFLAGS=-modcacherw go install github.com/rakyll/hey@v0.1.3 >/dev/null
  cycle go github.com/rakyll/hey hey 'go install -- github.com/rakyll/hey@latest$' 'rm -- /home/user/go/bin/hey$'
  install go github.com/rakyll/hey 'go install -- github.com/rakyll/hey@latest$'
}
for part in "${@:-cargo python npm go}"; do for p in $part; do "t_$p"; done; done
exit $fail
