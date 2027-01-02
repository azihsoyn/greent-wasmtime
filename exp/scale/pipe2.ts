import { go, Channel, Mutex } from "greent:threads";
class Item { value: number; constructor(v: number) { this.value = v; } }
// Without a promise when nobody has to wait.
class Quick<T> {
  lock: Mutex = new Mutex(); values: (T | null)[] = []; first = 0; count = 0; closed = false; room: number;
  full: Channel<number> = new Channel<number>(1); empty: Channel<number> = new Channel<number>(1); givers = 0; takers = 0;
  constructor(room: number) { this.room = room; for (let i = 0; i < room; i++) this.values.push(null); }
  give(v: T): boolean {
    this.lock.lock();
    if (this.count === this.room) { this.givers++; this.lock.unlock(); return false; }
    let at = this.first + this.count; if (at >= this.room) at -= this.room;
    this.values[at] = v; this.count++;
    const wake = this.takers > 0; if (wake) this.takers--;
    this.lock.unlock();
    if (wake) this.full.send(1);
    return true;
  }
  take(): T | null {
    this.lock.lock();
    if (this.count === 0) { if (!this.closed) this.takers++; this.lock.unlock(); return null; }
    const v = this.values[this.first]; this.values[this.first] = null; this.first++; if (this.first === this.room) this.first = 0; this.count--;
    const wake = this.givers > 0; if (wake) this.givers--;
    this.lock.unlock();
    if (wake) this.empty.send(1);
    return v;
  }
  close(): void { this.lock.lock(); this.closed = true; this.lock.unlock(); this.full.close(); }
}
async function qsend(ch: Quick<Item>, n: number): Promise<number> { for (let i = 0; i < n; i++) { const m = new Item(i); while (!ch.give(m)) await ch.empty.recv(); } return n; }
async function qtake(ch: Quick<Item>): Promise<number> {
  let sum = 0;
  while (true) { const m = ch.take(); if (m !== null) { sum += m.value; continue; } if (ch.closed && ch.count === 0) return sum; await ch.full.recv(); }
}
const mode = process.argv[2], n = Number(process.argv[3]), pairs = Number(process.argv[4] ?? "1"), room = Number(process.argv[5] ?? "256");
async function one(x: number): Promise<number> { return x; }
async function sender(ch: Channel<Item>, n: number): Promise<number> { for (let i = 0; i < n; i++) await ch.send(new Item(i)); return n; }
async function taker(ch: Channel<Item>): Promise<number> { let sum = 0; for await (const m of ch) sum += m.value; return sum; }
const t0 = performance.now();
let sum = 0, ops = n;
if (mode === "await") { for (let i = 0; i < n; i++) await Promise.resolve(); }
else if (mode === "async") { for (let i = 0; i < n; i++) sum += await one(i); }
else if (mode === "lock") { const m = new Mutex(); for (let i = 0; i < n; i++) { m.lock(); sum += i; m.unlock(); } }
else if (mode === "same") { // one thread: fill, then empty; nobody ever waits
  const ch = new Channel<Item>(256);
  for (let i = 0; i < n; i += 128) { for (let j = 0; j < 128; j++) await ch.send(new Item(j)); for (let j = 0; j < 128; j++) sum += (await ch.recv()).value!.value; }
} else if (mode === "ping") { // every message wakes the other thread
  const a = new Channel<Item>(1), b = new Channel<Item>(1);
  const other = go(async () => { let s = 0; for await (const m of a) { s += m.value; await b.send(m); } return s; });
  for (let i = 0; i < n; i++) { await a.send(new Item(i)); await b.recv(); }
  a.close(); sum = await other;
} else if (mode === "qsame") {
  const ch = new Quick<Item>(256);
  for (let i = 0; i < n; i += 128) { for (let j = 0; j < 128; j++) ch.give(new Item(j)); for (let j = 0; j < 128; j++) sum += ch.take()!.value; }
} else if (mode === "quick") {
  const ch = new Quick<Item>(room); const s: Promise<number>[] = [], r: Promise<number>[] = [];
  for (let i = 0; i < pairs; i++) { s.push(go(() => qsend(ch, n / pairs))); r.push(go(() => qtake(ch))); }
  await Promise.all(s); ch.close(); for (const x of await Promise.all(r)) sum += x;
} else { // pipe
  const ch = new Channel<Item>(room); const s: Promise<number>[] = [], r: Promise<number>[] = [];
  for (let i = 0; i < pairs; i++) { s.push(go(() => sender(ch, n / pairs))); r.push(go(() => taker(ch))); }
  await Promise.all(s); ch.close(); for (const x of await Promise.all(r)) sum += x;
}
const ms = performance.now() - t0;
console.log(`${mode} ${(ms * 1e6 / ops).toFixed(1)} ns each, sum ${sum}`);
