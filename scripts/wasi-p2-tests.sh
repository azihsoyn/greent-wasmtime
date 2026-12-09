#!/bin/sh
# Runs Wasmtime's WASI 0.2 test programs (crates/test-programs, the ones its
# p2 sync tests run with the default setup) as components through greent:
# each one gets a fresh directory preopened as `.` and the argument `.`, as in
# Wasmtime's tests, and must exit 0. The official wasi-testsuite has no 0.2
# tests. Needs the wasm32-wasip2 target.
# usage: scripts/wasi-p2-tests.sh   (GREENT_BIN overrides the binary)
set -u
cd "$(dirname "$0")/.."
BIN=$(cd "$(dirname "${GREENT_BIN:-target/release/greent}")" && pwd)/$(basename "${GREENT_BIN:-target/release/greent}")
OUT=$(pwd)/target/wasi-p2-tests
TESTS="
p1_fd_filestat_get p1_fd_flags_set p1_fd_readdir p1_file_pread_pwrite
p1_file_seek_tell p1_file_truncation p1_file_unbuffered_write
p1_poll_oneoff_files p1_readlink p1_file_write p1_path_open_lots
p1_sleep_quickly_but_lots
p2_sleep p2_random p2_big_random_buf p2_stream_pollable_correct
p2_pollable_correct p2_adapter_badfd p2_file_read_write p2_close_preopen
p2_nofollow_errors p2_path_exists p2_path_open_create_existing
p2_path_open_missing p2_remove_nonempty_directory p2_symlink_create
p2_fd_advise p2_symlink_filestat p2_remove_directory p2_dangling_symlink
p2_dir_fd_op_failures p2_fd_filestat_set p2_interesting_paths
p2_path_filestat p2_path_link p2_path_open_dirfd_not_dir p2_path_open_preopen
p2_path_open_read_write p2_path_rename p2_path_symlink_trailing_slashes
p2_symlink_loop p2_unlink_file_trailing_slashes p2_dangling_fd p2_empty_write
p2_file_settime_overflow p2_clocks_zero_wait p2_clock_time_get
"
# Not run:
# - The network tests (tcp, udp, ip_name_lookup): greent gives a component no
#   network.
# - p1_file_read_write and p1_renumber: they fail on the wasmtime CLI too when
#   built for wasm32-wasip2, whose linker brings its own (older) p1 adapter.
CLI="p2_cli_args p2_cli_env p2_cli_exit_with_code p2_cli_exit_failure"
bins=""
for t in $TESTS $CLI; do bins="$bins --bin $t"; done
# shellcheck disable=SC2086
(cd vendor/wasmtime-src && CARGO_TARGET_DIR="$OUT" cargo build --quiet --release -p test-programs --target wasm32-wasip2 $bins) || exit 1
pass=0
fails=0
for t in $TESTS; do
  dir=$(mktemp -d)
  out=$(cd "$dir" && "$BIN" --dir .::. "$OUT/wasm32-wasip2/release/$t.wasm" . </dev/null 2>&1)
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
w="$OUT/wasm32-wasip2/release"
cli 0 "$w/p2_cli_args.wasm" hello this '' 'is an argument' 'with 🚩 emoji'
cli 0 --env frabjous=day --env callooh=callay "$w/p2_cli_env.wasm"
cli 42 "$w/p2_cli_exit_with_code.wasm"
cli 1 "$w/p2_cli_exit_failure.wasm"
echo "wasi p2 tests: passed=$pass failed=$fails"
[ $fails -eq 0 ]
