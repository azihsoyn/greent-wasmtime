import { go, Channel } from "greent:threads";
const a = new Channel<number>(), b = new Channel<number>();
const t = go(async () => { await a.recv(); await b.send(1); });
await b.recv(); await a.send(1); await t;
