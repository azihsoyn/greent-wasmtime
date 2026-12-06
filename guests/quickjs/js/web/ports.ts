console.log(String(new MessageChannel().port1), new MessageChannel().port1 instanceof MessagePort);
try { new MessagePort(); } catch (e) { console.log("MessagePort():", (e as Error).name); }
const { port1, port2 } = new MessageChannel();
const local = new Promise((resolve) => {
    port1.onmessage = (e) => { console.log("port1 got", e.data, e.target === port1); resolve(0); };
});
port2.addEventListener("message", (e: MessageEvent) => { console.log("port2 got", e.data); port2.postMessage(e.data * 2); });
port2.start();
port1.postMessage(21);
await local;
// a port sent to a worker (after the exchange above, so the output has one order)
const ch = new MessageChannel();
const w = new Worker("./port-worker.ts", { type: "module" });
w.postMessage({ port: ch.port2 }, [ch.port2]);
ch.port1.onmessage = (e) => { console.log("from worker port", e.data); ch.port1.close(); w.terminate(); };
ch.port1.postMessage("hello");

