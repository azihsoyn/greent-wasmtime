import { Worker, MessageChannel, receiveMessageOnPort, SHARE_ENV, resourceLimits, isMainThread } from "node:worker_threads";
import process from "node:process";

// ports: Node style listeners, receiveMessageOnPort, close event
const { port1, port2 } = new MessageChannel();
port2.postMessage({ n: 1 });
console.log("receiveMessageOnPort", JSON.stringify(receiveMessageOnPort(port1)), receiveMessageOnPort(port1));
const closed = new Promise((r) => port1.on("close", () => { console.log("port1 closed"); r(0); }));
port1.once("message", (v: number) => { console.log("once", v); port1.close(); });
port2.postMessage(7);
await closed;

// a port sent to a worker; eval; stdout; resourceLimits; process.exit in a worker
const ch = new MessageChannel();
const w = new Worker(`
  import("node:worker_threads").then(({ parentPort }) =>
    parentPort.once("message", ({ port }) => port.on("message", (v) => port.postMessage(v + 1))));
`, { eval: true });
w.postMessage({ port: ch.port2 }, [ch.port2]);
ch.port1.on("message", (v: number) => { console.log("eval worker via port", v); ch.port1.close(); w.terminate(); });
ch.port1.postMessage(41);
await new Promise((r) => w.on("exit", r));

const out = new Worker("./prints.ts", { stdout: true, resourceLimits: { maxOldGenerationSizeMb: 64 } });
let text = "";
out.stdout.on("data", (s: string) => { text += s; });
const code = await new Promise((r) => out.on("exit", r));
console.log("stdout", JSON.stringify(text), "exit", code, out.resourceLimits.maxOldGenerationSizeMb);

const big = new Worker("./hog.ts", { resourceLimits: { maxOldGenerationSizeMb: 8 } });
big.on("error", (e: Error) => console.log("limit:", e.name, e.message));
await new Promise((r) => big.on("exit", r));

console.log("main", isMainThread, typeof SHARE_ENV, JSON.stringify(resourceLimits), process.platform, process.argv.length > 1, typeof process.env, typeof process.hrtime.bigint());
