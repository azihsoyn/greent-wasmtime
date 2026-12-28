#!/bin/sh
# Runs Wasmtime's WASI 0.2 and 0.3 test programs (crates/test-programs, the
# ones its p2 sync and p3 tests run) as components through greent: each one
# gets a fresh directory preopened as `.` and the argument `.`, as in
# Wasmtime's tests, and must exit 0. The official wasi-testsuite has no 0.2
# or 0.3 tests. As Wasmtime does, builds the 0.3 programs for wasm32-wasip3 and
# the others for wasm32-wasip2; Rust has a std for the first since 1.100 at the
# latest, not in 1.98 (RUSTUP_TOOLCHAIN chooses the toolchain).
# usage: scripts/wasi-component-tests.sh   (GREENT_BIN overrides the binary)
set -u
cd "$(dirname "$0")/.."
BIN=$(cd "$(dirname "${GREENT_BIN:-target/release/greent}")" && pwd)/$(basename "${GREENT_BIN:-target/release/greent}")
OUT=$(pwd)/target/wasi-component-tests
TESTS="
p2_sleep p2_random p2_big_random_buf p2_stream_pollable_correct
p2_pollable_correct p2adapted_adapter_badfd p2_file_read_write p2_close_preopen
p2_nofollow_errors p2_path_exists p2_path_open_create_existing
p2_path_open_missing p2_remove_nonempty_directory p2_symlink_create
p2_fd_advise p2_symlink_filestat p2_remove_directory p2_dangling_symlink
p2_dir_fd_op_failures p2_fd_filestat_set p2_interesting_paths
p2_path_filestat p2_path_link p2_path_open_dirfd_not_dir p2_path_open_preopen
p2_path_open_read_write p2_path_rename p2_path_symlink_trailing_slashes
p2_symlink_loop p2_unlink_file_trailing_slashes p2_dangling_fd p2_empty_write
p2_file_settime_overflow p2_clocks_zero_wait p2_clock_time_get
p2_file_get_flags p2_file_pread_pwrite p2_file_read_write_interleaved
p2_file_stream_offsets p2_file_truncation p2_file_unbuffered_write
p2_path_open_lots p2_poll_files p2_read_directory p2_readlink
p2_sleep_quickly_but_lots p2_unicode_output
p3_big_random_buf p3_clocks_sleep p3_file_settime_overflow p3_file_write
p3_file_write_chunked p3_filesystem_file_read_write p3_random_imports
p3_readdir
"
# Run with --inherit-network --allow-ip-name-lookup, as Wasmtime's tests give
# them the network. The name lookups resolve public names (example.com and
# others), so they need DNS.
NET="
p2_ip_name_lookup p2_tcp_bind p2_tcp_busy_poll p2_tcp_connect p2_tcp_listen
p2_tcp_sample_application p2_tcp_sockopts p2_tcp_states p2_tcp_streams
p2_udp_bind p2_udp_connect p2_udp_sample_application
p2_udp_send_to_closed_receiver p2_udp_sockopts p2_udp_states p2_udp_stream
p3_sockets_ip_name_lookup p3_sockets_tcp_bind p3_sockets_tcp_busy_poll
p3_sockets_tcp_connect p3_sockets_tcp_listen p3_sockets_tcp_sample_application
p3_sockets_tcp_sockopts p3_sockets_tcp_states p3_sockets_tcp_streams
p3_sockets_udp_bind p3_sockets_udp_connect p3_sockets_udp_receive
p3_sockets_udp_sample_application p3_sockets_udp_send p3_sockets_udp_sockopts
p3_sockets_udp_states
"
# Not run:
# - p3_sockets_udp_send_race and p3_cli_deny_listen need a check on socket
#   addresses that the command line cannot express (allow TCP but no address,
#   or one forbidden address).
# - The p1_* programs: built for wasm32-wasip2, they run through the p1 adapter
#   that the Rust toolchain's linker brings, so they test that adapter, and
#   their results change with the Rust version (some fail on the wasmtime CLI
#   too).
# - p3_file_truncation_readonly, p3_file_hardlink_across_perms and
#   p3_file_rename_across_perms need a read-only preopen, and
#   p3_environment_named_imports imports the embedder defines: greent's
#   command line gives neither.
# - p3_cli_hello_stdout_post_return exports a function to be called by name
#   (`wasmtime run --invoke`), which greent's command line has no option for.
CLI="p2_cli_args p2_cli_env p2_cli_exit_with_code p2_cli_exit_failure
p3_cli p3_large_stdio_write p3_path_rename_trailing_slashes
p3_cli_hello_stdout p3_cli_much_stdout
p3_cli_random_limits p3_cli_read_stdin p2_udp_send_too_much
p3_cli_many_tasks p3_cli_many_stream
p2_api_proxy p3_api_proxy
p2_cli_serve_echo_env p2_cli_serve_sleep p3_cli_serve_sleep p3_cli_serve_post_return_spin"
p2=""
p3=""
for t in $TESTS $NET $CLI; do
  case $t in
    p3_*) p3="$p3 --bin $t" ;;
    *) p2="$p2 --bin $t" ;;
  esac
done
# build TARGET --bin NAME...
build() {
  target=$1
  shift
  (cd vendor/wasmtime-src && CARGO_TARGET_DIR="$OUT" cargo build --quiet --release -p test-programs --target "$target" "$@")
}
# shellcheck disable=SC2086
build wasm32-wasip2 $p2 || exit 1
# shellcheck disable=SC2086
build wasm32-wasip3 $p3 || exit 1
w="$OUT/programs"
rm -rf "$w"
mkdir -p "$w"
cp "$OUT"/wasm32-wasip2/release/p2*.wasm "$OUT"/wasm32-wasip3/release/p3_*.wasm "$w/"
pass=0
fails=0
net=""
for t in $TESTS - $NET; do
  [ "$t" = - ] && { net="--inherit-network --allow-ip-name-lookup"; continue; }
  dir=$(mktemp -d)
  # shellcheck disable=SC2086
  out=$(cd "$dir" && "$BIN" $net --dir .::. "$w/$t.wasm" . </dev/null 2>&1)
  rc=$?
  rm -rf "$dir"
  if [ $rc -eq 0 ]; then
    pass=$((pass + 1))
  else
    fails=$((fails + 1))
    echo "FAIL $t (exit $rc):"
    echo "$out" | tail -20
  fi
done
# Arguments, environment and exit codes, as Wasmtime's CLI tests check them.
cli() {
  want=$1
  shift
  "$BIN" "$@" </dev/null >/dev/null 2>&1
  rc=$?
  if [ $rc -eq "$want" ]; then
    pass=$((pass + 1))
  else
    fails=$((fails + 1))
    echo "FAIL $*: exit $rc, want $want"
  fi
}
cli 0 "$w/p2_cli_args.wasm" hello this '' 'is an argument' 'with 🚩 emoji'
cli 0 --env frabjous=day --env callooh=callay "$w/p2_cli_env.wasm"
cli 42 "$w/p2_cli_exit_with_code.wasm"
cli 1 "$w/p2_cli_exit_failure.wasm"
# WASI 0.3 programs that check their arguments, environment, standard streams
# or preopens, set up as Wasmtime's tests set them up.
check() {
  if [ "$1" -eq 0 ]; then
    pass=$((pass + 1))
  else
    fails=$((fails + 1))
    echo "FAIL $2"
  fi
}
dir=$(mktemp -d)
cp "$w/p3_cli.wasm" "$dir/p3_cli"
(cd "$dir" && "$BIN" --dir .::. --env A=B p3_cli . </dev/null >/dev/null 2>&1)
check $? p3_cli
(cd "$dir" && "$BIN" "$w/p3_large_stdio_write.wasm" . 2000000 </dev/null >/dev/null 2>&1)
check $? p3_large_stdio_write
mkdir "$dir/sandbox" "$dir/outside"
(cd "$dir" && "$BIN" --dir sandbox::sandbox "$w/p3_path_rename_trailing_slashes.wasm" </dev/null >/dev/null 2>&1)
check $? p3_path_rename_trailing_slashes
rm -rf "$dir"
for t in p3_cli_hello_stdout; do
  [ "$("$BIN" "$w/$t.wasm" </dev/null 2>/dev/null)" = "hello, world" ]
  check $? $t
done
[ "$("$BIN" "$w/p3_cli_much_stdout.wasm" "$(printf 'a%.0s' $(seq 4096))" 64 </dev/null 2>/dev/null | wc -c | tr -d ' ')" = 262144 ]
check $? p3_cli_much_stdout
"$BIN" "$w/p3_cli_random_limits.wasm" random 256 </dev/null >/dev/null 2>&1 &&
  "$BIN" "$w/p3_cli_random_limits.wasm" insecure 256 </dev/null >/dev/null 2>&1
check $? p3_cli_random_limits
printf 'hello!' | "$BIN" "$w/p3_cli_read_stdin.wasm" >/dev/null 2>&1
check $? p3_cli_read_stdin
# A datagram over the size WASI permits traps, as in Wasmtime's test.
"$BIN" --inherit-network "$w/p2_udp_send_too_much.wasm" </dev/null 2>&1 | grep -q "unpermitted: argument exceeds permitted size"
check $? p2_udp_send_too_much
# --max-resources caps both WASI's resources and the async ABI's tasks.
"$BIN" --max-resources 100 "$w/p3_cli_many_tasks.wasm" </dev/null 2>&1 | grep -q "resource table has no free keys"
check $? p3_cli_many_tasks
"$BIN" --max-resources 100 "$w/p3_cli_many_stream.wasm" </dev/null >/dev/null 2>&1
check $? p3_cli_many_stream
# `greent serve` with the WASI 0.2 proxy and the WASI 0.3 service, on greent's
# executor and on tokio's: GET / answers "hello, world!".
PORT=${GREENT_SERVE_TEST_PORT:-18187}
for t in p2_api_proxy p3_api_proxy; do
  for executor in greent tokio; do
    GREENT_SERVE_EXECUTOR=$executor "$BIN" serve --addr "127.0.0.1:$PORT" "$w/$t.wasm" >/dev/null 2>&1 &
    server=$!
    body=""
    for _ in $(seq 100); do
      body=$(curl -s "http://127.0.0.1:$PORT/") && break
      perl -e 'select(undef, undef, undef, 0.1)'
    done
    kill "$server"
    wait "$server" 2>/dev/null
    [ "$body" = "hello, world!" ]
    check $? "serve $t ($executor)"
  done
done
# serve_check NAME EXPECTED_STATUS STDERR_PATTERN SERVE_ARGS...: one request
# (with the header $REQUEST_HEADER if set); checks the status and, if the
# pattern is not empty, that the server printed it.
serve_check() {
  name=$1 want=$2 pattern=$3
  shift 3
  log="$OUT/serve-$name.log"
  "$BIN" serve --addr "127.0.0.1:$PORT" "$@" >/dev/null 2>"$log" &
  server=$!
  for _ in $(seq 100); do
    grep -q "Serving HTTP" "$log" && break
    perl -e 'select(undef, undef, undef, 0.1)'
  done
  status=$(curl -s -o "$OUT/serve-$name.body" -D "$OUT/serve-$name.headers" -w '%{http_code}' -m 30 ${REQUEST_HEADER:+-H "$REQUEST_HEADER"} "http://127.0.0.1:$PORT/")
  perl -e 'select(undef, undef, undef, 0.3)'
  kill "$server"
  wait "$server" 2>/dev/null
  [ "$status" = "$want" ] && { [ -z "$pattern" ] || grep -q "$pattern" "$log"; }
  check $? "serve $name"
}
# Headers from the command line replace the request's of the same name.
REQUEST_HEADER="env: BAR"
serve_check header 200 "" --env FOO=bar --env BAR=baz \
  -H "env: FOO" -H "env: BAR" -H "expect-env-count: 2" "$w/p2_cli_serve_echo_env.wasm"
REQUEST_HEADER=""
grep -qi '^env: bar' "$OUT/serve-header.headers"
check $? "serve header (response)"
# A request that never answers gets a 500 after --timeout, on both WASI versions.
serve_check timeout-p2 500 "guest timed out" --timeout 100ms "$w/p2_cli_serve_sleep.wasm"
serve_check timeout-p3 500 "guest timed out" --timeout 100ms "$w/p3_cli_serve_sleep.wasm"
# An instance spinning without yielding after its response is dropped.
serve_check post-return 200 "guest timed out" --post-return-timeout 1s "$w/p3_cli_serve_post_return_spin.wasm"
# An instance needing more memory than --max-memory-size is not created.
serve_check memory 500 "" --max-memory-size 64K "$w/p2_api_proxy.wasm"
serve_check memory-enough 200 "" --max-memory-size 64M "$w/p2_api_proxy.wasm"
# SIGTERM after a request, and a connection to --shutdown-addr, shut the
# server down: it exits with 0 and stops listening.
for executor in greent tokio; do
  for how in sigterm shutdown-addr; do
    log="$OUT/serve-shutdown.log"
    GREENT_SERVE_EXECUTOR=$executor "$BIN" serve --addr "127.0.0.1:$PORT" --shutdown-addr "127.0.0.1:$((PORT + 1))" \
      "$w/p2_api_proxy.wasm" >/dev/null 2>"$log" &
    server=$!
    for _ in $(seq 100); do
      grep -q "Listening for shutdown" "$log" && break
      perl -e 'select(undef, undef, undef, 0.1)'
    done
    body=$(curl -s -m 10 "http://127.0.0.1:$PORT/")
    if [ $how = sigterm ]; then kill -TERM "$server"; else curl -s -m 1 "http://127.0.0.1:$((PORT + 1))/" >/dev/null 2>&1; fi
    wait "$server"
    code=$?
    [ "$body" = "hello, world!" ] && [ $code -eq 0 ] && ! curl -s -m 1 "http://127.0.0.1:$PORT/" >/dev/null 2>&1
    check $? "serve shutdown by $how ($executor)"
  done
done
echo "wasi component tests: passed=$pass failed=$fails"
[ $fails -eq 0 ]
