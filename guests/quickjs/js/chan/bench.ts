// Channel timings: bench.ts [roundtrip|local|local-try|stream|stream-try] N
//   roundtrip: N round trips between this thread and a task (two unbuffered channels)
//   local: N sends and receives on one thread (a buffered channel, nothing waits)
//   local-try: the same with trySend and tryRecv
//   stream: N values from a task to this thread (capacity 1,024)
//   stream-try: the same, trying trySend and tryRecv before waiting
import { go, Channel } from "qjs:tasks";
import { echo, produce, produceTry } from "./benchwork.ts";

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
} else if (mode === "local") {
    const ch = new Channel<number>(1);
    for (let i = 0; i < N; i++) {
        await ch.send(i);
        await ch.recv();
    }
} else if (mode === "local-try") {
    const ch = new Channel<number>(1);
    for (let i = 0; i < N; i++) {
        ch.trySend(i);
        ch.tryRecv();
    }
} else {
    const ch = new Channel<number>(1024);
    const done = go(mode === "stream" ? produce : produceTry, ch, N);
    if (mode === "stream") {
        for await (const _ of ch);
    } else {
        for (;;) {
            const r = ch.tryRecv() ?? await ch.recv();
            if (r.done) break;
        }
    }
    await done;
}
console.log(`${mode}: ${((performance.now() - start) * 1000 / N).toFixed(2)} us each`);
