import { go } from "greent:threads";
class Item {
  id: number;
  value: number;
  next: Item | null;
  constructor(id: number, value: number, next: Item | null) { this.id = id; this.value = value; this.next = next; }
}
class Report {
  ms: number; pause: number; pauses: number; sum: number;
  constructor(ms: number, pause: number, pauses: number, sum: number) { this.ms = ms; this.pause = pause; this.pauses = pauses; this.sum = sum; }
}
// `live` items that stay, in chunks, so that no list is long.
function keep(live: number): Item[] {
  const kept: Item[] = [];
  for (let i = 0; i < live; i += 100) {
    let list: Item | null = null;
    for (let j = 0; j < 100; j++) list = new Item(i + j, j, list);
    kept.push(list!);
  }
  return kept;
}
// Makes `count` items that are garbage at once, in batches of 1,000, and one in `store` batches replaces a kept list.
function churn(kept: Item[], count: number, store: number, seed: number): Report {
  let sum = 0, worst = 0, pauses = 0, at = seed;
  const start = performance.now();
  let last = start;
  for (let i = 0; i < count; i += 1000) {
    let list: Item | null = null;
    for (let k = 0; k < 100; k++) {
      list = null;
      for (let j = 0; j < 10; j++) {
        list = new Item(i, j, list);
        sum = (sum + list.value) | 0;
      }
    }
    if (kept.length > 0 && (i / 1000) % store === 0) {
      at = (at * 1103 + 12345) % kept.length;
      let fresh: Item | null = null;
      for (let j = 0; j < 100; j++) fresh = new Item(j, j, fresh);
      kept[at] = fresh!;
    }
    const now = performance.now();
    const gap = now - last;
    if (gap > worst) worst = gap;
    if (gap > 1) pauses++;
    last = now;
  }
  return new Report(last - start, worst, pauses, sum);
}
const threads = Number(process.argv[2]), live = Number(process.argv[3]), count = Number(process.argv[4]);
const kept = keep(live);
const start = performance.now();
const jobs: Promise<Report>[] = [];
for (let t = 0; t < threads; t++) jobs.push(go(() => churn(kept, count, 10, t + 1)));
const done = await Promise.all(jobs);
let worst = 0, pauses = 0;
for (const r of done) { if (r.pause > worst) worst = r.pause; pauses += r.pauses; }
console.log(`ms ${(performance.now() - start).toFixed(1)} worst ${worst.toFixed(1)} pauses ${(pauses / threads).toFixed(1)} kept ${kept.length}`);
