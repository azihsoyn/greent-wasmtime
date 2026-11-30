#!/bin/sh
# Runs mnwasm with a 120 s alarm and reports peak RSS. Usage: scripts/run.sh [mnwasm args...]
cd "$(dirname "$0")/.." || exit 1
/usr/bin/time -l perl -e 'alarm 120; exec @ARGV' ./target/release/mnwasm "$@" 2>&1 \
  | grep -v -E '^\s+[0-9]+ +(average|involuntary|voluntary|block|page|swaps|messages|signals|instructions|cycles|peak memory|minor|major)' \
  | sed -E 's/^ *([0-9]+) +maximum resident set size/max_rss=\1/'
