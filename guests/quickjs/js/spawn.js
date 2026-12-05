// Starts N workers, waits until each has said it is ready, then has one
// worker echo M messages. usage: qjs spawn.js N M [worker file, ./echo.js]
import * as os from "qjs:os";
import * as std from "qjs:std";
const N = +scriptArgs[1], M = +scriptArgs[2], file = scriptArgs[3] ?? "./echo.js";
const now = () => os.now() / 1000; // ms
let t0 = now(), ready = 0;
const workers = [];
for (let i = 0; i < N; i++) {
    const w = new os.Worker(file);
    w.onmessage = () => { if (++ready === N) spawned(); };
    workers.push(w);
}
function spawned() {
    const t1 = now();
    print(`spawn ${N}: ${(t1 - t0).toFixed(1)} ms (${((t1 - t0) * 1000 / N).toFixed(1)} us each)`);
    for (const w of workers) w.onmessage = null;
    const w = workers[0];
    let n = 0, t2 = now();
    w.onmessage = () => {
        if (++n < M) { w.postMessage(n); return; }
        const t3 = now();
        print(`round trip: ${((t3 - t2) * 1000 / M).toFixed(1)} us`);
        std.exit(0);
    };
    w.postMessage(0);
}
