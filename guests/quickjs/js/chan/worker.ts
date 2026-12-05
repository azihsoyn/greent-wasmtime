// A Web Worker that adds what it receives on the channel it is sent.
import type { Channel } from "qjs:channel";
self.onmessage = async (e: MessageEvent<Channel<number>>) => {
    let total = 0;
    for await (const v of e.data) total += v;
    postMessage(total);
    close();
};
