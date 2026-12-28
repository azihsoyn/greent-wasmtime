// Threads that sort names in the order of a dictionary and merge what they
// have, with errors that each thread's checks expect.
import { go, Mutex, Channel } from "greent:threads";
import assert from "node:assert/strict";
import { inspect, types } from "node:util";

class Clash extends Error { readonly at: number; constructor(at: number) { super(`clash ${at}`); this.at = at; } }
class Run {
  readonly names: string[];
  constructor(names: string[]) { this.names = names; }
  static merge(a: Run, b: Run): Run {
    const out: string[] = [];
    let i = 0, j = 0;
    while (i < a.names.length || j < b.names.length) {
      if (j >= b.names.length || (i < a.names.length && a.names[i].localeCompare(b.names[j]) <= 0)) out.push(a.names[i++]);
      else out.push(b.names[j++]);
    }
    return new Run(out);
  }
  [inspect.custom](depth: number) { return `Run(${this.names.length}, ${depth})`; }
}

const parts = ["é", "e", "Z", "z", "Å", "a", "ñ", "N", "か", "が", "ö", "o"];
const name = (i: number) => parts[(i * 7) % 12] + parts[(i * 5 + 3) % 12] + parts[(i >> 4) % 12] + (i % 97);

const runs = new Channel<Run>(8), lock = new Mutex();
let caught = 0;
const workers = Array.from({ length: 6 }, (_, t) => go(async () => {
  const mine = Array.from({ length: 1500 }, (_, i) => name(t * 1500 + i)).sort((a, b) => a.localeCompare(b));
  assert.throws(() => { throw new Clash(t); }, Clash);
  await assert.rejects(async () => { await null; throw new Clash(t); }, (e: unknown) => types.isNativeError(e) && e.message === `clash ${t}`);
  lock.run(() => { caught++; });
  await runs.send(new Run(mine));
}));
let all = new Run([]);
for (let t = 0; t < 6; t++) all = Run.merge(all, (await runs.recv()).value!);
await Promise.all(workers);
console.log(caught, all, { all });
console.log(all.names.every((x, i) => i === 0 || all.names[i - 1].localeCompare(x) <= 0));
console.log(all.names.filter((_, i) => i % 600 === 0));
