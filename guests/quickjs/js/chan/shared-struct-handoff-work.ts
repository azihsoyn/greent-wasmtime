import type { Channel } from "qjs:tasks";

const Box = new SharedStructType(["n", "link"]);

// Adds 1 to each struct it gets and sends it back, until it gets null.
export async function echoStruct(ping: Channel<any>, reply: Channel<any>): Promise<void> {
    for (;;) {
        const { value } = await ping.recv();
        if (value === null) return;
        value.n = value.n + 1;
        const x = new Box();
        x.link = value;
        value.link = x;
        await reply.send(value);
    }
}
