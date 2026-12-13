// greent only: the Go program's modes with qjs:tasks (go() and channels)
//   tasks.ts spawn N | hold K | pingpong N | fib P N T
import { go, Channel } from "qjs:tasks";
import { noop, echo, block, fibs } from "./tasks-work.ts";
import process from "node:process";

const [mode, x = "0", y = "0", z = "0"] = process.argv.slice(2);
const n = +x;
const t0 = performance.now();
if (mode === "spawn") {
    await go(noop); // the pool's Workers start here
    const t = performance.now();
    for (let i = 0; i < n; i++) await go(noop);
    console.log(`spawn ${((performance.now() - t) * 1000 / n).toFixed(2)} us each`);
} else if (mode === "hold") {
    const ch = new Channel<number>();
    const all = Array.from({ length: n }, () => go(block, ch));
    await go(noop);
    console.log(`hold ${n} started in ${(performance.now() - t0).toFixed(1)} ms`);
    process.exit(0);
    await Promise.all(all);
} else if (mode === "pingpong") {
    const ping = new Channel<number>(), pong = new Channel<number>();
    const done = go(echo, ping, pong);
    await ping.send(0); await pong.recv();
    const t = performance.now();
    for (let i = 0; i < n; i++) { await ping.send(i); await pong.recv(); }
    console.log(`pingpong ${((performance.now() - t) * 1000 / n).toFixed(2)} us each`);
    await ping.send(-1); await done;
} else if (mode === "fib") {
    await Promise.all(Array.from({ length: n }, () => go(fibs, +y, +z)));
    console.log(`fib ${n} tasks ${(performance.now() - t0).toFixed(0)} ms`);
} else {
    throw new Error(`unknown mode ${mode}`);
}
