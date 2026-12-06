const { port1, port2 } = new MessageChannel();
port1.onmessage = (e) => console.log("port1 got", e.data, e.target === port1);
port2.addEventListener("message", (e: MessageEvent) => { console.log("port2 got", e.data); port2.postMessage(e.data * 2); });
port2.start();
port1.postMessage(21);
// a port sent to a worker
const ch = new MessageChannel();
const w = new Worker("./port-worker.ts", { type: "module" });
w.postMessage({ port: ch.port2 }, [ch.port2]);
ch.port1.onmessage = (e) => { console.log("from worker port", e.data); ch.port1.close(); w.terminate(); };
ch.port1.postMessage("hello");
console.log(String(port1), port1 instanceof MessagePort);
try { new MessagePort(); } catch (e) { console.log("MessagePort():", (e as Error).name); }
