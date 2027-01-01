import { go, Channel, Mutex } from "greent:threads";
// The same work, split among `threads`. Modes: compute, trees, live, map, pipe. scale.go and Scale.java do the same.
class Report {
  worst: number; over: number; sum: number;
  constructor(worst: number, over: number, sum: number) { this.worst = worst; this.over = over; this.sum = sum; }
}
// The longest time between two steps of a thread, and how many took over 1 ms.
class Clock {
  last: number = performance.now(); worst: number = 0; over: number = 0;
  tick(): void {
    const now = performance.now(), gap = now - this.last;
    if (gap > this.worst) this.worst = gap;
    if (gap > 1) this.over++;
    this.last = now;
  }
}
function compute(from: number, to: number, step: number): Report {
  const c = new Clock();
  let sum = 0;
  for (let i = from; i < to; i += step) {
    let n = i | 0, k = 0;
    for (let j = 0; j < 2000; j++) { n = (Math.imul(n, 1103515245) + 12345) | 0; if ((n & 4) !== 0) k++; else k ^= n >>> 28; }
    sum += k;
    if ((i & 255) === from) c.tick();
  }
  return new Report(c.worst, c.over, sum);
}
class Tree { left: Tree | null; right: Tree | null; constructor(l: Tree | null, r: Tree | null) { this.left = l; this.right = r; } }
function make(d: number): Tree { return d === 0 ? new Tree(null, null) : new Tree(make(d - 1), make(d - 1)); }
function count(t: Tree): number { return t.left === null ? 1 : 1 + count(t.left) + count(t.right!); }
function trees(n: number): Report {
  const c = new Clock();
  let sum = 0;
  for (let i = 0; i < n; i++) { sum += count(make(8)); c.tick(); }
  return new Report(c.worst, c.over, sum);
}
class Item {
  id: number; value: number; next: Item | null;
  constructor(id: number, value: number, next: Item | null) { this.id = id; this.value = value; this.next = next; }
}
function list(n: number): Item { let l: Item | null = null; for (let j = 0; j < n; j++) l = new Item(j, j, l); return l!; }
function live(kept: Item[], n: number, seed: number, every: number): Report {
  const c = new Clock();
  let sum = 0, at = seed;
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < 100; k++) sum += list(10).value;
    if (i % every === 0) { at = (at * 1103 + 12345) % kept.length; kept[at] = list(100); }
    c.tick();
  }
  return new Report(c.worst, c.over, sum);
}
class Shard { lock: Mutex = new Mutex(); map: Map<number, number> = new Map(); }
function shared(shards: Shard[], n: number, seed: number): Report {
  const c = new Clock();
  let x = seed;
  for (let i = 0; i < n; i++) {
    x = (Math.imul(x, 1103515245) + 12345) | 0;
    const key = (x >>> 8) & 0xffff, s = shards[key & 63];
    s.lock.run(() => { s.map.set(key, (s.map.get(key) ?? 0) + 1); });
    if ((i & 255) === 0) c.tick();
  }
  return new Report(c.worst, c.over, n);
}
const mode = process.argv[2], threads = Number(process.argv[3]), scale = Number(process.argv[4]);
const kept: Item[] = [], shards: Shard[] = [];
if (mode === "live" || mode === "uneven") for (let i = 0; i < 20000; i++) kept.push(list(100));
if (mode === "map") for (let i = 0; i < 64; i++) shards.push(new Shard());
const start = performance.now();
const jobs: Promise<Report>[] = [];
if (mode === "pipe") {
  // Each message is an object, and each thread runs a sender and a receiver.
  const ch = new Channel<Item>(256), senders: Promise<number>[] = [];
  for (let t = 0; t < threads; t++) {
    senders.push(go(async () => { const n = 400000 * scale / threads; for (let i = 0; i < n; i++) await ch.send(new Item(i, 1, null)); return n; }));
    jobs.push(go(async () => { const c = new Clock(); let sum = 0; for await (const m of ch) { sum += m.value; c.tick(); } return new Report(c.worst, c.over, sum); }));
  }
  await Promise.all(senders);
  ch.close();
} else for (let t = 0; t < threads; t++) {
  if (mode === "compute") jobs.push(go(() => compute(t, 256000 * scale, threads)));
  else if (mode === "trees") jobs.push(go(() => trees(48000 * scale / threads)));
  else if (mode === "live") jobs.push(go(() => live(kept, 24000 * scale / threads, t + 1, 10)));
  // The first thread makes as much as all the others together.
  else if (mode === "uneven") jobs.push(go(() => live(kept, (t === 0 ? 12000 : 12000 / (threads - 1)) * scale, t + 1, 10)));
  // Nothing but garbage; and each thread with an array of its own.
  else if (mode === "nostore") jobs.push(go(() => live([list(1)], 24000 * scale / threads, t + 1, 1e9)));
  else if (mode === "own") jobs.push(go(() => { const own: Item[] = []; for (let i = 0; i < 20000 / threads; i++) own.push(list(100)); return live(own, 24000 * scale / threads, t + 1, 10); }));
  else jobs.push(go(() => shared(shards, 8000000 * scale / threads, t + 1)));
}
const done = await Promise.all(jobs);
const ms = performance.now() - start;
let worst = 0, over = 0, sum = 0;
for (const r of done) { if (r.worst > worst) worst = r.worst; over += r.over; sum += r.sum; }
console.log(`ms ${ms.toFixed(1)} worst ${worst.toFixed(3)} over ${over} sum ${sum}`);
