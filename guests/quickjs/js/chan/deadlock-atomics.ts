// A worker blocked in Atomics.wait that nobody will notify, and the main
// thread waiting for its message.
const w = new Worker("./atomics-wait.ts", { type: "module" });
w.onmessage = (e) => console.log("not reached", e.data);
w.postMessage(new SharedArrayBuffer(4));
console.log("waiting");
