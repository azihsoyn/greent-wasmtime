import type { Channel } from "qjs:tasks";

// Answers each ping with ping + 1 until it gets a negative one.
export async function echo(ping: Channel<number>, reply: Channel<number>): Promise<void> {
    for (;;) {
        const { value } = await ping.recv();
        if (value! < 0) return;
        await reply.send(value! + 1);
    }
}

// Sends 0 .. n - 1 and closes the channel (unless told not to).
export async function produce(ch: Channel<number>, n: number, close = true): Promise<void> {
    for (let i = 0; i < n; i++) await ch.send(i);
    if (close) ch.close();
}

// Receives until the channel is closed; returns how many.
export async function drain(ch: Channel<number>): Promise<number> {
    let n = 0;
    for await (const _ of ch) n++;
    return n;
}

// The same, waiting only when trySend cannot send.
export async function produceTry(ch: Channel<number>, n: number): Promise<void> {
    for (let i = 0; i < n; i++) if (!ch.trySend(i)) await ch.send(i);
    ch.close();
}
