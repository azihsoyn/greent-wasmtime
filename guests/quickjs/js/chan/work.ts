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
