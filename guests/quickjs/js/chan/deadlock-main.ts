// The main thread waits on a channel nobody can send on.
import { Channel } from "qjs:channel";
console.log("waiting");
await new Channel<number>().recv();
console.log("not reached");
