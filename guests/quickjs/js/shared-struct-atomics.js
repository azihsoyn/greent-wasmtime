// Atomics on shared struct fields, Atomics.Mutex and Atomics.Condition:
// every worker adds 1 to one counter under a mutex and to another with
// compareExchange, appends to a string under the mutex, and signals a
// condition when done; the main thread waits on it and checks that no
// update was lost. The workers allocate garbage so that the shared heap is
// collected while threads hold and wait for the mutex.
// usage: shared-struct-atomics.js [workers] [iterations per worker] [garbage per iteration]
const W = +(scriptArgs[1] ?? 8);
const N = +(scriptArgs[2] ?? 20000);
const G = +(scriptArgs[3] ?? 1);
const Shared = new SharedStructType(["locked", "cas", "text", "done", "mutex", "cond"]);
const s = new Shared();
s.locked = 0;
s.cas = 0;
s.text = "";
s.done = 0;
s.mutex = new Atomics.Mutex();
s.cond = new Atomics.Condition();

let fails = 0;
const check = (ok, what) => { if (!ok) { fails++; console.log("FAIL", what); } };

const workers = [];
for (let i = 0; i < W; i++) {
  const w = new Worker("./shared-struct-atomics-worker.js");
  w.postMessage({ s, n: N, garbage: G });
  workers.push(w);
}
const woke = Atomics.Mutex.lock(s.mutex, () => {
  let waits = 0;
  while (s.done < W) {
    Atomics.Condition.wait(s.cond, s.mutex);
    waits++;
  }
  return waits;
});
for (const w of workers) w.terminate();
check(woke >= 1, "the main thread waited");
check(s.locked === W * N, `locked ${s.locked}, want ${W * N}`);
check(s.cas === W * N, `cas ${s.cas}, want ${W * N}`);
check(s.text.length === W * (N / 1000), `text length ${s.text.length}`);
check(s.mutex instanceof Atomics.Mutex && s.cond instanceof Atomics.Condition, "fields keep the mutex and condition");
console.log(fails === 0 ? `ok ${W} workers` : `${fails} failures`);
