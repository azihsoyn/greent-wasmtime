import { parentPort, workerData } from "node:worker_threads";
function fib(n: number): number { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
let r = 0;
for (let i = 0; i < workerData.times; i++) r += fib(workerData.n);
parentPort!.postMessage(r);
