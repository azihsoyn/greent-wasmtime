// Two tasks, each waiting for the other to send first.
import { go, Channel } from "qjs:tasks";
import { relay } from "./work.ts";
const a = new Channel<number>(), b = new Channel<number>();
console.log("waiting");
await Promise.all([go(relay, a, b), go(relay, b, a)]);
console.log("not reached");
