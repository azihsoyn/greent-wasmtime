import { go, Mutex, Channel } from "greent:threads";

// A priority queue that extends Array, shared by several threads.
class Heap<T> extends Array<T> {
  #before: (a: T, b: T) => boolean;
  constructor(before: (a: T, b: T) => boolean) { super(); this.#before = before; }
  add(x: T): this {
    let i = this.push(x) - 1;
    while (i > 0) {
      const up = (i - 1) >> 1;
      if (!this.#before(this[i], this[up])) break;
      [this[i], this[up]] = [this[up], this[i]];
      i = up;
    }
    return this;
  }
  take(): T | undefined {
    if (this.length === 0) return undefined;
    const top = this[0], last = this.pop()!;
    if (this.length > 0) {
      this[0] = last;
      for (let i = 0; ;) {
        let c = 2 * i + 1;
        if (c >= this.length) break;
        if (c + 1 < this.length && this.#before(this[c + 1], this[c])) c++;
        if (!this.#before(this[c], this[i])) break;
        [this[i], this[c]] = [this[c], this[i]];
        i = c;
      }
    }
    return top;
  }
}

interface Task { id: number; at: number }
const heap = new Heap<Task>((a, b) => a.at < b.at || (a.at === b.at && a.id < b.id)), lock = new Mutex(), done = new Channel<number>(8);
for (let t = 0; t < 4; t++) go(async () => { for (let i = 0; i < 500; i++) { const id = t * 500 + i; lock.run(() => { heap.add({ id, at: (id * 7919) % 1009 }); }); } await done.send(500); });
let added = 0;
for (let t = 0; t < 4; t++) added += (await done.recv()).value ?? 0;
console.log(added, heap.length);
const out: Task[] = [];
for (let x = heap.take(); x; x = heap.take()) out.push(x);
console.log(out.length, out.every((x, i) => i === 0 || out[i - 1].at <= x.at), out.slice(0, 3), out.at(-1));
