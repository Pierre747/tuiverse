# Shared by the tests that run in containers. Sourced, not run.
set -euo pipefail
[ -f /.dockerenv ] || { echo "container only" >&2; exit 1; }

fail=0
check() { if grep -qE -- "$2" <<<"$3"; then echo "ok   $1"; else echo "FAIL $1"; echo "$3" | head -20; fail=1; fi; }
refute() { if grep -qE -- "$2" <<<"$3"; then echo "FAIL $1"; echo "$3" | head -20; fail=1; else echo "ok   $1"; fi; }

id "${user:=user}" >/dev/null 2>&1 || useradd -m "$user"
home=$(getent passwd "$user" | cut -d: -f6)
path="$home/.local/bin:/usr/local/bin:/usr/bin"
# What a proxy or a test image needs, and nothing else.
keep=(); while read -r v; do keep+=("$v=${!v}"); done < <(compgen -e | grep -E '^(HTTPS?_PROXY|https?_proxy|SSL_CERT_FILE|GIT_SSL_CAINFO|CURL_CA_BUNDLE|NODE_EXTRA_CA_CERTS|CARGO_HTTP_CAINFO|HOMEBREW_.*)$' || true)
run() { runuser -u "$user" -- env -i HOME="$home" LANG=C TERM=xterm "${keep[@]}" PATH="$path" "$@" 2>&1 || true; }
# On a terminal, answering yes once the question is there, then to the manager.
tty() { # <command>
  local fifo out; fifo=$(mktemp -u); out=$(mktemp); mkfifo "$fifo"
  run script -qefc "$1" /dev/null <"$fifo" >"$out" & local pid=$!
  exec 9>"$fifo"
  for _ in $(seq 300); do ! grep -q 'y/N' "$out" || break; kill -0 $pid 2>/dev/null || break; sleep 0.2; done
  while kill -0 $pid 2>/dev/null; do echo y >&9 2>/dev/null || true; sleep 1; done
  wait $pid || true; exec 9>&-; tr -d '\r' <"$out"
}
done_well() { refute "$1" "did not succeed|^error" "$2"; }

# Nothing else would say why a script stopped.
trap 'echo "stopped at line $LINENO" >&2' ERR
