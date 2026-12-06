import * as std from "qjs:std";
import { Channel } from "qjs:channel";
// two channels holding each other, and a ring of three, dropped
for (let i = 0; i < 100000; i++) {
    const a = new Channel<unknown>(1), b = new Channel<unknown>(1), c = new Channel<unknown>(1);
    a.trySend(b); b.trySend(a);
    if (i % 2) { b.tryRecv(); b.trySend(c); c.trySend(a); }
}
std.gc();
// still reachable: must not be freed
const keep = new Channel<unknown>(1), other = new Channel<unknown>(1);
keep.trySend(other); other.trySend(keep);
std.gc();
const got = keep.tryRecv()!.value as Channel<unknown>;
console.log("reachable", got.tryRecv()!.value === undefined ? "?" : "ok");
