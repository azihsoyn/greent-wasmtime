// Channel timings: bench.ts [roundtrip|local|local-try|stream|stream-try|select|fanin|fanout] N
//   roundtrip: N round trips between this thread and a task (two unbuffered channels)
//   local: N sends and receives on one thread (a buffered channel, nothing waits)
//   local-try: the same with trySend and tryRecv
//   stream: N values from a task to this thread (capacity 1,024)
//   stream-try: the same, trying trySend and tryRecv before waiting
//   select: N sends on one thread, each received with select over two channels
//   fanin: N values from 8 tasks to this thread (capacity 4)
//   fanout: N values from this thread to 8 tasks (capacity 4)
import { go, Channel, select } from "qjs:tasks";
import { echo, produce, produceTry, drain } from "./benchwork.ts";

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
} else if (mode === "fanin") {
    const ch = new Channel<number>(4);
    const done = Promise.all(Array.from({ length: 8 }, () => go(produce, ch, N / 8, false)));
    let n = 0;
    while (n < N) { await ch.recv(); n++; }
    await done;
} else if (mode === "fanout") {
    const ch = new Channel<number>(4);
    const done = Promise.all(Array.from({ length: 8 }, () => go(drain, ch)));
    for (let i = 0; i < N; i++) await ch.send(i);
    ch.close();
    await done;
} else if (mode === "select") {
    const a = new Channel<number>(1), b = new Channel<number>(1);
    for (let i = 0; i < N; i++) {
        (i & 1 ? a : b).trySend(i);
        await select([a, b]);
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
