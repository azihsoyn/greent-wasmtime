// Not a deadlock: the main thread notifies the waiting worker.
const sab = new SharedArrayBuffer(4);
const w = new Worker("./atomics-wait.ts", { type: "module" });
w.onmessage = (e) => { console.log(e.data); w.terminate(); };
w.postMessage(sab);
const i32 = new Int32Array(sab);
const tick = () => { if (Atomics.notify(i32, 0) === 0) Promise.resolve().then(tick); };
tick();
