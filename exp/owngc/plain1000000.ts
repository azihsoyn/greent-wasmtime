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
const N = 100000000;
const r = churn(keep(1000000), N, 10, 1); console.log(`${(r.ms * 1e6 / N).toFixed(2)} ns per object, worst ${r.pause.toFixed(1)} ms, ${r.sum}`);
