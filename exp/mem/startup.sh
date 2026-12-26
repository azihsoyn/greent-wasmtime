#!/bin/sh
# Where the time of starting a program whose code is cached goes: functions, kernel included, and system calls.
# usage: startup.sh GREENT WASM
set -u
lscpu | grep 'Model name'
"$1" "$2" hello > /dev/null
cat > /tmp/loop.sh <<L
i=0
while [ \$i -lt 300 ]; do "$1" "$2" hello > /dev/null; i=\$((i + 1)); done
L
sudo sysctl -q kernel.perf_event_paranoid=-1 kernel.kptr_restrict=0
sudo apt-get install -y -q strace > /dev/null 2>&1
PERF=$(ls /usr/lib/linux-tools/*/perf /usr/lib/linux-tools-*/perf 2>/dev/null | head -1)
# As root the cache is another directory: fill it first.
sudo sh -c "\"$1\" \"$2\" hello" > /dev/null
sudo "${PERF:-perf}" record -g -q -F 20000 -o /tmp/p.data sh /tmp/loop.sh > /dev/null 2>&1
for by in dso symbol; do
    echo "TOP $by"
    sudo "${PERF:-perf}" report -i /tmp/p.data --comm greent --no-children -g none --sort $by --stdio 2>/dev/null | grep -v '^#' | grep -v '^$' | cut -c1-160 | head -60
done
echo "TOP with callees"
sudo "${PERF:-perf}" report -i /tmp/p.data --comm greent --children -g none --sort symbol --stdio 2>/dev/null | grep -v '^#' | grep -v '^$' | cut -c1-170 | head -130
echo "TIMELINE"
strace -f -r "$1" "$2" hello 2>&1 | cut -c1-150 | sed -n '/cwasm/,$p' | head -700
