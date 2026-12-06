import { Worker, parentPort } from "node:worker_threads";
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const wt = require("node:worker_threads");
console.log("same instance", wt.Worker === Worker, require("worker_threads").parentPort === parentPort, typeof require("process").exit);
try { require("fs"); } catch (e) { console.log("fs:", (e as Error).name); }
const w = new Worker(`
  const { parentPort, workerData } = require("worker_threads");
  parentPort.postMessage(workerData * 2);
`, { eval: true, workerData: 21 });
w.on("message", (v: number) => console.log("eval with require:", v));
await new Promise((r) => w.on("exit", r));
