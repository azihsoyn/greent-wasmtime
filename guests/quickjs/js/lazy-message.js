// Sends a Date, a Float32Array and a Map to a worker that has used none of
// them (so reading the message creates them there), and prints what comes back.
import * as os from "qjs:os";
const w = new os.Worker("./echo.js");
w.onmessage = (e) => {
    if (e.data === "ready") {
        w.postMessage({ d: new Date(0), a: new Float32Array([1.5, 2.5]), m: new Map([["k", 1]]) });
        return;
    }
    const { d, a, m } = e.data;
    print(d.toISOString(), d instanceof Date, a[1], a instanceof Float32Array, m instanceof Map ? m.get("k") : typeof m);
    w.onmessage = null;
};
