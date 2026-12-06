import type { Channel } from "qjs:tasks";

// Answers each ping with ping + 1 until it gets a negative one.
export async function echo(ping: Channel<number>, reply: Channel<number>): Promise<void> {
    for (;;) {
        const { value } = await ping.recv();
        if (value! < 0) return;
        await reply.send(value! + 1);
    }
}
