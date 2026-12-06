import { select } from "qjs:tasks";
import type { Channel } from "qjs:tasks";

// Sends from, from + 1, ..., to - 1, then returns how many it sent.
export async function produce(ch: Channel<number>, from: number, to: number): Promise<number> {
    for (let i = from; i < to; i++) await ch.send(i);
    return to - from;
}

// Adds what it receives until the channel is closed.
export async function sum(ch: Channel<number>): Promise<number> {
    let total = 0;
    for await (const v of ch) total += v;
    return total;
}

// Answers each ping with ping + 1 until it gets a negative one.
export async function pong(ping: Channel<number>, reply: Channel<number>): Promise<string> {
    for (;;) {
        const { value } = await ping.recv();
        if (value! < 0) return "pong done";
        await reply.send(value! + 1);
    }
}

// Sends an object holding a channel, over a channel.
export async function nested(outer: Channel<{ ch: Channel<string> }>): Promise<void> {
    const { value } = await outer.recv();
    await value!.ch.send("through a channel in a message");
}

// Receives from both channels until both are closed; returns the sums.
export async function merge(a: Channel<number>, b: Channel<number>): Promise<string> {
    const sums = [0, 0];
    let open = [a, b];
    const idx = [0, 1];
    while (open.length > 0) {
        const r = await select(open);
        if (r.done) {
            open = open.filter((_, i) => i !== r.index);
            idx.splice(r.index, 1);
        } else {
            sums[idx[r.index]] += r.value as number;
        }
    }
    return sums.join(" ");
}

// Sends n values with select (one case per send), then returns.
export async function selectSend(ch: Channel<number>, from: number, n: number): Promise<number> {
    for (let i = from; i < from + n; i++) await select([[ch, i]]);
    return n;
}

// Receives n values with select and returns their sum.
export async function selectRecv(ch: Channel<number>, n: number): Promise<number> {
    let total = 0;
    for (let i = 0; i < n; i++) total += (await select([ch])).value as number;
    return total;
}

// Receives one value with recv().
export async function recvOne(ch: Channel<string>): Promise<string> {
    return (await ch.recv()).value!;
}

// Receives one value on 'from' and sends it plus one on 'to'.
export async function relay(from: Channel<number>, to: Channel<number>): Promise<string> {
    const { value } = await from.recv();
    await to.send(value! + 1);
    return "relay done";
}
