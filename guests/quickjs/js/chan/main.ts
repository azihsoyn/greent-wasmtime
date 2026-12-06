import { go, Channel } from "qjs:tasks";
import { produce, sum, pong, nested } from "./work.ts";

// One producer, unbuffered, consumed here.
{
    const ch = new Channel<number>();
    const done = go(produce, ch, 0, 1000).then(() => ch.close());
    let total = 0;
    for await (const v of ch) total += v;
    await done;
    console.log("unbuffered", total);
}

// Four producers, a buffered channel, a consumer task.
{
    const ch = new Channel<number>(16);
    const total = go(sum, ch);
    const sent = await Promise.all([0, 1, 2, 3].map((k) => go(produce, ch, k * 1000, (k + 1) * 1000)));
    ch.close();
    console.log("buffered", sent.reduce((a, b) => a + b), await total);
}

// Two channels between this thread and a task.
{
    const ping = new Channel<number>(), reply = new Channel<number>();
    const p = go(pong, ping, reply);
    let n = 0;
    for (let i = 0; i < 1000; i++) {
        await ping.send(n);
        n = (await reply.recv()).value!;
    }
    await ping.send(-1);
    console.log("ping-pong", n, await p);
}

// A channel inside a message on another channel.
{
    const outer = new Channel<{ ch: Channel<string> }>(), inner = new Channel<string>(1);
    const p = go(nested, outer);
    await outer.send({ ch: inner });
    console.log((await inner.recv()).value);
    await p;
}

// Closing.
{
    const ch = new Channel<number>(2);
    await ch.send(1);
    ch.close();
    ch.close();
    await ch.send(2).catch((e) => console.log("send after close:", e.name, e.message));
    console.log("recv", JSON.stringify(await ch.recv()), JSON.stringify(await ch.recv()));
    console.log(String(ch), new Channel() instanceof Channel);
    try { new Channel(-1); } catch (e) { console.log("capacity -1:", (e as Error).name); }
}

// Sends and receives that do not wait.
{
    const un = new Channel<number>();
    console.log("unbuffered try", un.trySend(1), un.tryRecv());
    const r = un.recv();
    console.log("with a receiver", un.trySend(2), un.trySend(3), (await r).value);
    const ch = new Channel<number>(1);
    console.log("buffered try", ch.trySend(1), ch.trySend(2), JSON.stringify(ch.tryRecv()), ch.tryRecv());
    ch.close();
    console.log("closed try", JSON.stringify(ch.tryRecv()));
    try { ch.trySend(4); } catch (e) { console.log("trySend after close:", (e as Error).name); }
}

// A channel sent to a Web Worker.
{
    const { Channel: C } = await import("qjs:channel");
    const ch = new C<number>(4);
    const w = new Worker("./worker.ts", { type: "module" });
    const total = new Promise((resolve) => { w.onmessage = (e) => resolve(e.data); });
    w.postMessage(ch);
    for (let i = 1; i <= 100; i++) await ch.send(i);
    ch.close();
    console.log("web worker", await total, C === Channel);
}
