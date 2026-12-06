import { go, Channel, select, trySelect } from "qjs:tasks";
import { produce, sum, pong, nested, merge, selectSend, selectRecv, recvOne } from "./work.ts";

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

// select: a task merging two channels fed by two other tasks.
{
    const a = new Channel<number>(), b = new Channel<number>(4);
    const merged = go(merge, a, b);
    await Promise.all([go(produce, a, 0, 500), go(produce, b, 1000, 1500)]);
    a.close();
    b.close();
    console.log("select merge", await merged);
}

// select: which case goes, random choice, send cases, errors.
{
    const a = new Channel<number>(1), b = new Channel<number>(1);
    console.log("trySelect none", trySelect([a, b]));
    const counts = [0, 0];
    for (let i = 0; i < 1000; i++) {
        a.trySend(1);
        b.trySend(2);
        counts[trySelect([a, b])!.index]++;
    }
    console.log("both chosen", counts[0] > 100 && counts[1] > 100);
    const un = new Channel<string>();
    const waiting = un.recv();
    console.log("send case", JSON.stringify(trySelect([[un, "hi"]])), (await waiting).value);
    const later = select([un]);
    await un.send("late");
    console.log("select waits", JSON.stringify(await later));
    un.close();
    await select([[un, "x"]]).catch((e) => console.log("select send after close:", e.name));
    console.log("select closed", JSON.stringify(trySelect([un])));
    try { trySelect([]); } catch (e) { console.log("no cases:", (e as Error).name); }
    try { trySelect([1]); } catch (e) { console.log("not a channel:", (e as Error).name); }
}

// select meets select on an unbuffered channel.
{
    const un = new Channel<string>();
    const [s1, s2] = await Promise.all([select([[un, "a"]]), select([un])]);
    console.log("select-select same thread", s1.index, s2.value);
    const late = select([[un, "z"]]);
    console.log("select send, then recv in a task", await go(recvOne, un), (await late).index);
    const r = select([un]);
    console.log("trySend to a waiting select", un.trySend("t"), (await r).value);
    const w = select([[un, "u"]]);
    console.log("tryRecv from a waiting select", JSON.stringify(un.tryRecv()), (await w).index);
    const ch = new Channel<number>();
    const sums = await Promise.all([
        go(selectSend, ch, 0, 300), go(selectSend, ch, 1000, 300),
        go(selectRecv, ch, 200), go(selectRecv, ch, 200), go(selectRecv, ch, 200)]);
    console.log("select-select between tasks", sums[0] + sums[1], sums[2] + sums[3] + sums[4]);
}

// length and capacity; strings of 8- and 16-bit characters.
{
    const c = new Channel<string>(3);
    c.trySend("abc");
    c.trySend("日本語 😀");
    console.log("len/cap", c.length, c.capacity, new Channel().capacity);
    console.log("strings", c.tryRecv()!.value, c.tryRecv()!.value, c.length);
}

// A send to an unbuffered channel where a recv() waits is done at once.
{
    const h = new Channel<number>();
    const r = h.recv();
    let done = false;
    h.send(1).then(() => { done = true; });
    await Promise.resolve();
    console.log("handoff", done, (await r).value);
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
