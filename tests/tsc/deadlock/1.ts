import { Channel } from "greent:threads";
const ch = new Channel<number>();
console.log("a");
await ch.recv();
console.log("b");
