// N workers each add 1 to a shared counter M times with Atomics.add. Another
// worker blocks in Atomics.wait until all of them are done, then reports.
// (The main thread may not block, as in browsers.)
import * as os from "qjs:os";
const N = +scriptArgs[1], M = +scriptArgs[2];
const a = new Int32Array(new SharedArrayBuffer(8));
const waiter = new os.Worker("./atomics-worker.js");
waiter.onmessage = (e) => { print(`counter ${e.data} (expected ${N * M})`); waiter.onmessage = null; };
waiter.postMessage({ a, N, M: 0 });
for (let i = 0; i < N; i++) new os.Worker("./atomics-worker.js").postMessage({ a, N, M });
