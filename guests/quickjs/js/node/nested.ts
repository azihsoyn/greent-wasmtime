import { Worker, parentPort, workerData } from "node:worker_threads";

// echoes every message from the parent through a worker of its own, workerData times
const inner = new Worker("./echo.ts");
let left = workerData as number;
inner.on("message", (m) => {
    parentPort!.postMessage(m);
    if (--left > 0) inner.postMessage(m + 1);
    else { inner.terminate(); parentPort!.close(); }
});
inner.postMessage(1);
