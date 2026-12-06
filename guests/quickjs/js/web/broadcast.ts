// BroadcastChannel across threads, and a transferred port detached here
const workers = [1, 2].map((i) => new Worker("./bc-worker.ts", { type: "module", name: `w${i}` }));
const bc = new BroadcastChannel("news");
const local = new BroadcastChannel("news");
const other = new BroadcastChannel("sports");
other.onmessage = () => console.log("wrong channel!");
const got: string[] = [];
const all = new Promise((resolve) => {
    bc.onmessage = (e) => { got.push(e.data); if (got.length === 3) resolve(0); };
});
local.onmessage = (e) => { if (e.data === "ping") local.postMessage("local saw ping"); };
await Promise.all(workers.map((w) => new Promise((r) => { w.onmessage = r; })));  // both subscribed
bc.postMessage("ping");
await all;
console.log("broadcast", got.sort().join(" | "), bc.name);
for (const w of workers) w.terminate();
bc.close(); local.close(); other.close();
try { bc.postMessage(1); } catch (e) { console.log("after close:", (e as Error).name); }

const { port1, port2 } = new MessageChannel();
const w = new Worker("./port-worker.ts", { type: "module" });
w.postMessage({ port: port2 }, [port2]);
port2.postMessage("dropped");  // detached here: does nothing
port2.onmessage = () => console.log("detached port got a message!");
port1.onmessage = (e) => { console.log("transferred port works:", e.data); port1.close(); w.terminate(); };
port1.postMessage("hi");
