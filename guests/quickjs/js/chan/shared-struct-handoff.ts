// Fiber handoffs during collections: this thread and a task pass a shared
// struct back and forth over unbuffered channels (each wait hands the worker
// to the other thread's fiber), each allocating structs, while Workers
// allocate garbage so that the shared heap is collected meanwhile.
// usage: shared-struct-handoff.ts [round trips] [garbage workers] [garbage per worker]
import { go, Channel } from "qjs:tasks";
import { echoStruct } from "./shared-struct-handoff-work.ts";

const N = +(scriptArgs[1] ?? 200000), G = +(scriptArgs[2] ?? 4), GN = +(scriptArgs[3] ?? 3000000);
const Box = new SharedStructType(["n", "link"]);
let fails = 0;
const check = (ok: boolean, what: string) => { if (!ok) { fails++; console.log("FAIL", what); } };

const garbage = Array.from({ length: G }, () => new Promise<void>((resolve) => {
    const w = new Worker("./shared-struct-handoff-garbage.js");
    w.onmessage = () => { w.terminate(); resolve(); };
    w.postMessage(GN);
}));

const ping = new Channel<any>(), reply = new Channel<any>();
const done = go(echoStruct, ping, reply);
const b = new Box();
b.n = 0;
let keep = new Box();
for (let i = 0; i < N; i++) {
    await ping.send(b);
    const { value } = await reply.recv();
    if (value !== b || b.n !== i + 1) { check(false, `round ${i}: n ${b.n}`); break; }
    const t = new Box();
    t.link = keep;
    if (i % 100 === 0) keep = t;
}
await ping.send(null);
await done;
await Promise.all(garbage);
check(b.link instanceof Object && b.link.link === b, "the task's struct links back");
console.log(fails === 0 ? `ok ${N} round trips` : `${fails} failures`);
