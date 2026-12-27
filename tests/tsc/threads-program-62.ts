// A word index built by several threads, with lists that begin empty and have no types.
import { go, Mutex, Channel } from "greent:threads";
const docs = Array.from({ length: 240 }, (_, i) => ({ id: i, text: ["red fox", "blue sky over", "a red sky", "fox and hound"][i % 4] + " n" + (i % 7) }));
function words(text: string) { const out = []; for (const w of text.split(/\s+/)) if (w.length > 1) out.push(w.toLowerCase()); return out; }
async function* parts<T>(xs: T[], n: number) { const buf = []; for (const x of xs) { buf.push(x); if (buf.length === n) yield buf.splice(0); } if (buf.length) yield buf; }
const lock = new Mutex(), index = new Map<string, number[]>(), log = [], jobs = new Channel<{ id: number; text: string }[]>(4);
const workers = [];
for (let w = 0; w < 6; w++) workers.push(go(async () => {
  const seen = []; let n = 0;
  for await (const batch of jobs) {
    const found = [];
    for (const d of batch) for (const word of words(d.text)) found.push({ word, id: d.id });
    lock.run(() => { for (const { word, id } of found) { const at = index.get(word); if (at) at.push(id); else index.set(word, [id]); } log.push(batch.length); });
    for (const f of found) if (!seen.includes(f.word)) seen.push(f.word);
    n += found.length;
  }
  return { n, seen };
}));
for await (const p of parts(docs, 7)) await jobs.send(p);
jobs.close();
const done = await Promise.all(workers);
const all = []; for (const d of done) all.push(...d.seen);
console.log(done.reduce((n, d) => n + d.n, 0), new Set(all).size, log.length, log.reduce((a, b) => a + b, 0));
const top = []; for (const [word, ids] of [...index].sort(([a], [b]) => (a < b ? -1 : 1))) { ids.sort((a, b) => a - b); top.push([word, ids.length, ids[0], ids[ids.length - 1]].join(":")); }
console.log(top.join(" "));
console.log(await Array.fromAsync(parts([1, 2, 3, 4, 5], 2), p => p.length));
