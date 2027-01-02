import { go, Mutex } from "greent:threads";
class Entry { key: number; text: string; next: Entry | null; tags: number[]; constructor(k: number, n: Entry | null) { this.key = k; this.text = "value " + k; this.next = n; this.tags = [k, k + 1, k + 2]; } }
class Shard { lock: Mutex = new Mutex(); map: Map<number, Entry> = new Map(); ring: number[] = []; at: number = 0; }
const mode = process.argv[2], threads = Number(process.argv[3]), secs = Number(process.argv[4]), keep = Number(process.argv[5]);
const shards: Shard[] = []; for (let i = 0; i < 64; i++) shards.push(new Shard());
const per = Math.max(1, Math.floor(keep / 64));
// A cache that replaces its oldest entry: what is old dies all the time.
function cache(seed: number, end: number): number {
  let x = seed | 0, n = 0;
  while (performance.now() < end) for (let i = 0; i < 256; i++) {
    x = (Math.imul(x, 1103515245) + 12345) | 0; const key = (x >>> 4) & 0xffffff, s = shards[key & 63];
    s.lock.lock();
    if (!s.map.has(key)) { const e = new Entry(key, null); s.map.set(key, e); if (s.ring.length < per) s.ring.push(key); else { s.map.delete(s.ring[s.at]); s.ring[s.at] = key; s.at = (s.at + 1) % per; } }
    s.lock.unlock(); n++;
  }
  return n;
}
// Requests: each makes objects that die with it; `keep` stay from the start.
function requests(end: number): number {
  let n = 0;
  while (performance.now() < end) { let l: Entry | null = null; for (let i = 0; i < 200; i++) l = new Entry(i, l); const o = JSON.stringify(l!.tags) + l!.text; if (o.length > 0) n++; }
  return n;
}
// Batches: each thread builds a big result, uses it and drops it.
function batches(end: number): number {
  let n = 0; const size = Math.floor(keep / threads);
  while (performance.now() < end) { const all: Entry[] = []; for (let i = 0; i < size; i++) all.push(new Entry(i, null)); let t = 0; for (const e of all) t += e.tags[1]; if (t > 0) n++; }
  return n;
}
const kept: Entry[] = []; if (mode === "requests") for (let i = 0; i < keep; i++) kept.push(new Entry(i, null));
const end = performance.now() + secs * 1000, jobs: Promise<number>[] = [];
for (let t = 0; t < threads; t++) jobs.push(go(() => mode === "cache" ? cache(t + 1, end) : mode === "batches" ? batches(end) : requests(end)));
let sum = 0; for (const n of await Promise.all(jobs)) sum += n;
console.log(`${mode} ${sum} ${kept.length}`);
