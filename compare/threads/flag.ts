import { workerData } from "node:worker_threads";
// Answers each 1 in a[0] with 0, until a[0] is 2.
const a = new Int32Array(workerData as SharedArrayBuffer);
for (;;) {
    while (Atomics.load(a, 0) === 0) Atomics.wait(a, 0, 0);
    if (Atomics.load(a, 0) === 2) break;
    Atomics.store(a, 0, 0);
    Atomics.notify(a, 0);
}
