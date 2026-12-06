// Not a deadlock: the tasks wait, but a timer will send.
import * as os from "qjs:os";
import { go, Channel } from "qjs:tasks";
import { relay } from "./work.ts";
const a = new Channel<number>(), b = new Channel<number>();
const done = go(relay, a, b);
os.setTimeout(() => a.send(41), 50);
console.log("relayed", (await b.recv()).value, await done);
