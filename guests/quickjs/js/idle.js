// Starts N workers that wait for messages, reports when all are ready, then
// keeps them waiting for S seconds (to measure memory from outside).
// usage: qjs idle.js N S
import * as os from "qjs:os";
const N = +scriptArgs[1], S = +scriptArgs[2];
let ready = 0;
const workers = [];
for (let i = 0; i < N; i++) {
    const w = new os.Worker("./echo.js");
    w.onmessage = () => {
        w.onmessage = null;
        if (++ready === N) { print("ready"); os.setTimeout(() => { for (const w of workers) w.postMessage(0); }, S * 1000); }
    };
    workers.push(w);
}
