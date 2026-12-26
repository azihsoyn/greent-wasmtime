#!/bin/sh
# Where the time of starting a program whose code is cached goes: functions, page faults and system calls.
# usage: startup.sh GREENT WASM
set -u
lscpu | grep 'Model name'
sleep 3
"$1" "$2" hello > /dev/null
cat > /tmp/loop.sh <<L
i=0
while [ \$i -lt 400 ]; do "$1" "$2" hello > /dev/null; i=\$((i + 1)); done
L
sudo sysctl -q kernel.perf_event_paranoid=-1 kernel.kptr_restrict=0
sudo apt-get install -y -q strace > /dev/null 2>&1
PERF=$(ls /usr/lib/linux-tools/*/perf /usr/lib/linux-tools-*/perf 2>/dev/null | head -1)
PERF=${PERF:-perf}
# As root the cache is another directory: fill it first.
sudo sh -c "\"$1\" \"$2\" hello" > /dev/null
show() { grep -v '^#' | grep -v '^$' | cut -c1-150 | head -$1; }
sudo "$PERF" record -g -q -F 20000 -o /tmp/p.data sh /tmp/loop.sh > /dev/null 2>&1
for by in dso symbol; do
    echo "TOP $by"
    sudo "$PERF" report -i /tmp/p.data --comm greent --no-children -g none --sort $by --stdio 2>/dev/null | show 40
done
echo "TOP with callees"
sudo "$PERF" report -i /tmp/p.data --comm greent --children -g none --sort symbol --stdio 2>/dev/null | show 170
sudo "$PERF" record -g -q -e page-faults -c 1 -d -o /tmp/f.data "$1" "$2" hello > /dev/null 2>&1
echo "FAULTS by what was touched"
sudo "$PERF" report -i /tmp/f.data --no-children -g none -n --sort dso_daddr --stdio 2>/dev/null | show 20
echo "FAULTS by caller"
sudo "$PERF" report -i /tmp/f.data --children -g none -n --sort symbol --stdio 2>/dev/null | show 60
echo "SECTIONS"
readelf -SW "$1" | grep -E 'rela|data|bss|text|eh_frame|got' | cut -c1-110
echo "CALLS"
strace -f -c "$1" "$2" hello 2>&1 | head -30
echo "TIMELINE"
strace -f -r "$1" "$2" hello 2>&1 | cut -c1-130 | head -420
