# one.sh COMPONENT NAME=COMMAND...: syscalls, context switches and a profile per request with one connection
W=$1; shift
lscpu | grep 'Model name'
PERF=$(ls /usr/lib/linux-tools/*/perf /usr/lib/linux-tools-*/perf 2>/dev/null | head -1)
sudo sysctl -q kernel.perf_event_paranoid=-1 kernel.kptr_restrict=0
port=8300
for s in "$@"; do
  name=${s%%=*}; port=$((port+1))
  taskset -c 0-2 ${s#*=} --addr 127.0.0.1:$port "$W" > /dev/null 2>&1 &
  sleep 1
  P=$(pgrep -f -- "--addr 127.0.0.1:$port" | tail -1)
  load() { taskset -c 3 wrk -t1 -c1 -d$1s http://127.0.0.1:$port/ | awk '/requests in/ {print $1}'; }
  load 1 > /dev/null
  echo "=== $name"
  load 4 > n & sudo "$PERF" stat -p $P -e task-clock,context-switches,cpu-migrations,page-faults -- sleep 3.5 2>&1 | grep -E "task-clock|context|migr|faults"; wait %+ 2>/dev/null; sleep 1
  echo "ONE $name requests in 4 s: $(cat n)"
  load 4 > n & sudo timeout 3.5 strace -c -f -p $P 2>&1 | head -25; sleep 1.5
  echo "ONE $name requests in 4 s under strace: $(cat n)"
  load 4 > n & sudo "$PERF" record -q -e cpu-clock -F 5000 -g -p $P -o p.data -- sleep 3.5 > /dev/null 2>&1; sleep 1
  sudo "$PERF" report -i p.data --no-children -g none --sort comm,dso 2>/dev/null | grep -v "^#" | grep . | head -12 | sed "s/^/DSO $name /"
  sudo "$PERF" report -i p.data --no-children -g none --sort sym 2>/dev/null | grep -v "^#" | grep . | head -45 | cut -c1-120 | sed "s/^/SYM $name /"
  sudo kill $P; sleep 0.5
done
