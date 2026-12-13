import { parentPort, workerData } from "node:worker_threads";
// The asking side of `atomics`, in a Worker: QuickJS, like browsers, does not
// let the main thread block in Atomics.wait.
const a = new Int32Array(workerData.sab as SharedArrayBuffer), n = workerData.n as number;
const t = performance.now();
for (let i = 0; i < n; i++) {
    Atomics.store(a, 0, 1);
    Atomics.notify(a, 0);
    while (Atomics.load(a, 0) === 1) Atomics.wait(a, 0, 1);
}
const us = (performance.now() - t) * 1000 / n;
Atomics.store(a, 0, 2);
Atomics.notify(a, 0);
parentPort!.postMessage(us);
