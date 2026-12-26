import { go, Mutex, Channel } from "greent:threads";
// Many locks, channels and threads that end, with garbage in between.
let bad = 0;
for (let r = 0; r < 60; r++) {
  const m = new Mutex(), ch = new Channel<number>(r % 3), out = new Channel<number>();
  let n = 0;
  const makers = Array.from({ length: 5 }, (_, i) => go(async () => { for (let k = 0; k < 40; k++) { m.run(() => { n++; }); await ch.send(k); } }));
  const takers = Array.from({ length: 3 }, () => go(async () => { let s = 0; for await (const v of ch) { m.run(() => { s += [v, 1, 2][0]; }); } await out.send(s); }));
  const all = (async () => { let s = 0; for (let i = 0; i < 3; i++) s += (await out.recv()).value as number; return s; })();
  await Promise.all(makers); ch.close();
  await Promise.all(takers);
  if (await all !== 3900 || n !== 200) bad++;
}
console.log("bad", bad);
