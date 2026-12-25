// `Worker`s of this same file: errors, exits, ports and shared memory.
import { Worker, isMainThread, parentPort, workerData, MessageChannel, receiveMessageOnPort } from "node:worker_threads";
import type { MessagePort } from "node:worker_threads";
interface Job { kind: string; port?: MessagePort; memory?: Int32Array; }
function start(job: Job, transfer: unknown[] = []): Worker {
  return new Worker(new URL(import.meta.url), { workerData: job, transferList: transfer });
}
function exited(w: Worker): Promise<number> { return new Promise<number>((r) => w.on("exit", (c: number) => r(c))); }
let state = 0;
if (isMainThread) {
  state = 5;
  const bad = start({ kind: "throw" }); const errors: string[] = [];
  bad.on("error", (e: Error) => { errors.push(e.name + " " + e.message + " " + (e instanceof RangeError)); });
  console.log(await exited(bad), errors);
  console.log(await exited(start({ kind: "exit" })), await exited(start({ kind: "code" })));
  const rejects = start({ kind: "reject" }); rejects.on("error", (e: Error) => console.log(e.message)); console.log(await exited(rejects));
  const idle = start({ kind: "idle" }); await new Promise<void>((r) => idle.once("message", () => r()));
  console.log(await idle.terminate(), await idle.terminate() === undefined ? "" : "");
  const { port1, port2 } = new MessageChannel();
  const w = start({ kind: "port", port: port2 }, [port2]); const got: string[] = [];
  port1.on("message", (m: string) => { got.push(m); if (got.length === 3) port1.close(); }); port1.postMessage("hello"); console.log(await exited(w), got);
  const memory = new Int32Array(new SharedArrayBuffer(8)); const ws = [1, 2, 3, 4].map(() => start({ kind: "memory", memory }));
  await Promise.all(ws.map(exited)); console.log(memory[0]);
  const c = new MessageChannel(); c.port1.postMessage({ a: [1, new Map([["k", 1]])] }); console.log(receiveMessageOnPort(c.port2), receiveMessageOnPort(c.port2));
  try { c.port1.postMessage(() => 1); } catch (e) { console.log((e as Error).name); }
  console.log(state);
} else {
  const job: Job = workerData;
  if (state !== 0) console.log("shared!");
  if (job.kind === "throw") throw new RangeError("from the worker");
  if (job.kind === "exit") { setTimeout(() => console.log("never"), 1000); process.exit(3); }
  if (job.kind === "code") process.exitCode = 4;
  if (job.kind === "reject") Promise.reject(new Error("rejected"));
  if (job.kind === "idle") { parentPort!.on("message", () => {}); parentPort!.postMessage(1); }
  if (job.kind === "port") { const p = job.port!; p.on("message", (m: string) => { p.postMessage(m + "!"); p.postMessage("b"); p.postMessage("c"); }); }
  if (job.kind === "memory") for (let i = 0; i < 25000; i++) Atomics.add(job.memory!, 0, 1);
}
