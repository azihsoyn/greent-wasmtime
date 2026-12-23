// A `Worker` with a file of its own, and its own copy of what both import.
import { Worker, isMainThread, threadId } from "node:worker_threads";
import { bump } from "./imports/bump.ts";
console.log(isMainThread, threadId, bump());
const w = new Worker(new URL("./imports/worker.ts", import.meta.url), { workerData: { n: 30, tag: "a" } });
const seen: string[] = [];
w.on("message", (m) => { seen.push(m.kind + ":" + m.value); if (m.kind === "ready") w.postMessage({ add: [1, 2, 3] }); });
w.on("error", (e) => console.log("error", e.message));
await new Promise<void>((done) => w.on("exit", (code) => { seen.push("exit " + code); done(); }));
console.log(seen.join(" "), bump());
