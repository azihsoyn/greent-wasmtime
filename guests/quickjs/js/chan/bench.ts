// Channel timings: bench.ts [roundtrip|local] N
//   roundtrip: N round trips between this thread and a task (two unbuffered channels)
//   local: N sends and receives on one thread (a buffered channel, nothing waits)
import { go, Channel } from "qjs:tasks";
import { echo } from "./benchwork.ts";

const mode = scriptArgs[1] ?? "roundtrip", N = +(scriptArgs[2] ?? 100000);
const start = performance.now();
if (mode === "roundtrip") {
    const ping = new Channel<number>(), reply = new Channel<number>();
    const done = go(echo, ping, reply);
    for (let i = 0; i < N; i++) {
        await ping.send(i);
        await reply.recv();
    }
    await ping.send(-1);
    await done;
} else {
    const ch = new Channel<number>(1);
    for (let i = 0; i < N; i++) {
        await ch.send(i);
        await ch.recv();
    }
}
console.log(`${mode}: ${((performance.now() - start) * 1000 / N).toFixed(2)} us each`);
