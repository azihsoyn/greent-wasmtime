// The same program for Node.js, Deno, Bun and greent (QuickJS):
//   main.ts spawn N       start a Worker, wait for its first message, terminate it; N times
//   main.ts hold K        K Workers alive at once (run.py reads the peak RSS)
//   main.ts pingpong N    N postMessage round trips with one Worker
//   main.ts atomics N     N round trips between two Workers through Atomics.wait / notify
//   main.ts fib P N T     P Workers each computing fib(N) T times
//   main.ts fib1 N T      the same on this thread, no Worker
// Prints one line: the mode and its number.
import { Worker } from "node:worker_threads";
import process from "node:process";

const [mode, x = "0", y = "0", z = "0"] = process.argv.slice(2);
const n = +x;

function first(w: Worker): Promise<unknown> {
    return new Promise((resolve) => w.once("message", resolve));
}
function fib(k: number): number { return k < 2 ? k : fib(k - 1) + fib(k - 2); }

const t0 = performance.now();
if (mode === "spawn") {
    for (let i = 0; i < n; i++) {
        const w = new Worker("./ready.ts");
        await first(w);
        await w.terminate();
    }
    console.log(`spawn ${((performance.now() - t0) * 1000 / n).toFixed(1)} us each`);
} else if (mode === "hold") {
    const ws = Array.from({ length: n }, () => new Worker("./ready.ts"));
    await Promise.all(ws.map(first));
    console.log(`hold ${n} ready in ${(performance.now() - t0).toFixed(1)} ms`);
    process.exit(0);
} else if (mode === "pingpong") {
    const w = new Worker("./echo.ts");
    let resolve: (v: unknown) => void = () => {};
    w.on("message", (m) => resolve(m));
    const next = () => new Promise((r) => { resolve = r; });
    await (w.postMessage(-1), next());
    const t = performance.now();
    for (let i = 0; i < n; i++) {
        const p = next();
        w.postMessage(i);
        await p;
    }
    console.log(`pingpong ${((performance.now() - t) * 1000 / n).toFixed(2)} us each`);
    await w.terminate();
} else if (mode === "atomics") {
    const sab = new SharedArrayBuffer(8);
    const answer = new Worker("./flag.ts", { workerData: sab });
    const ask = new Worker("./driver.ts", { workerData: { sab, n } });
    const us = await first(ask) as number;
    console.log(`atomics ${us.toFixed(2)} us each`);
    await new Promise((r) => answer.once("exit", r));
} else if (mode === "fib") {
    const ws = Array.from({ length: n }, () => new Worker("./fib.ts", { workerData: { n: +y, times: +z } }));
    await Promise.all(ws.map(first));
    console.log(`fib ${n} workers ${(performance.now() - t0).toFixed(0)} ms`);
} else if (mode === "fib1") {
    let r = 0;
    for (let i = 0; i < +y; i++) r += fib(n);
    console.log(`fib1 ${(performance.now() - t0).toFixed(0)} ms ${r > 0}`);
} else {
    throw new Error(`unknown mode ${mode}`);
}
