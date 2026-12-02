#!/bin/bash
# Thread-per-connection echo server (guests/cbench/echo.c), native and on greent:
# every connection is opened and held before any data flows, then all echo
# 1,000 bytes at once (examples/echo_load.rs).
# usage: scripts/c10k.sh CONNECTIONS [SOURCES]
#   needs guests/cbench/build.sh output (WASI_SDK) and a release build of greent.
#   SOURCES spreads client connections over 127.0.0.1..N (Linux only; one source
#   address has about 28,000 ephemeral ports, macOS about 16,000).
set -u
cd "$(dirname "$0")/.."
N=${1:?usage: scripts/c10k.sh CONNECTIONS [SOURCES]}
SOURCES=${2:-1}
TARGET=${CARGO_TARGET_DIR:-target}
cargo build --release --quiet --example echo_load || exit 1
B=$TARGET/release/greent
L=$TARGET/release/examples/echo_load
W=guests/cbench/out/echo-wasip1-threads.wasm
NATIVE=guests/cbench/out/echo-native
if [ "$(uname)" = Darwin ]; then TIME="/usr/bin/time -l"; else TIME="/usr/bin/time -f maxrss=%MKB"; fi
free_port() { python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'; }
OUT=$(mktemp -d)
for rt in native greent-1-worker greent; do
  port=$(free_port)
  case $rt in
    native) cmd="$NATIVE $N $port" ;;
    greent-1-worker) cmd="$B --workers 1 --tcplisten 127.0.0.1:$port $W $N" ;;
    greent) cmd="$B --tcplisten 127.0.0.1:$port $W $N" ;;
  esac
  # The server exits after serving N connections; the alarm stops it if the client fails.
  $TIME perl -e 'alarm 300; exec @ARGV' $cmd > "$OUT/server" 2>&1 &
  server=$!
  sleep 0.3
  client=$($L "127.0.0.1:$port" "$N" 1000 "$SOURCES" 2>&1 | tail -1)
  wait $server
  rss=$(awk '/maximum resident set size/ {printf "%d MB", $1 / 1048576} /maxrss=/ {sub("maxrss=", ""); printf "%d MB", $1 / 1024}' "$OUT/server")
  served=$(grep -oE 'served connections=[0-9]+|pthread_create failed.*' "$OUT/server" | head -1)
  printf '%-16s %s | %s | server RSS %s\n' "$rt" "$client" "${served:-server failed}" "$rss"
  # Let TIME_WAIT sockets from this run expire before the next one reuses ports.
  [ "$rt" = greent ] || sleep 40
done
rm -r "$OUT"
