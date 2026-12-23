import { parentPort, workerData, isMainThread, threadId } from "node:worker_threads";
import { bump } from "./bump.ts";
function fib(n: number): number { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
const data: { n: number; tag: string } = workerData;
let total = 0;
parentPort!.postMessage({ kind: "fib" + data.tag, value: fib(data.n) });
parentPort!.postMessage({ kind: "own", value: [isMainThread, threadId, bump()].join() });
parentPort!.postMessage({ kind: "ready", value: 0 });
parentPort!.on("message", (m) => { const add: number[] = m.add; for (const x of add) total += x; parentPort!.postMessage({ kind: "sum", value: total }); parentPort!.close(); });
