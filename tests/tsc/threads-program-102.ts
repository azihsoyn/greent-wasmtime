import { go, Mutex } from "greent:threads";

type Leaf = "" & { readonly __tag: unique symbol };
interface Tree<T> extends Map<string, T | Tree<T>> {
  get(key: Leaf): T | undefined;
  get(key: string): Tree<T> | undefined;
  set(key: Leaf, value: T): this;
  set(key: string, value: Tree<T>): this;
}
const LEAF = "" as Leaf;

class Words<T = any> {
  _tree: Tree<T> = new Map();
  _size: number | undefined = undefined;
  fetch(word: string, initial: () => T): T {
    this._size = undefined;
    let node = this._tree;
    for (const c of word) {
      let next = node.get(c);
      if (next === undefined) {
        next = new Map() as Tree<T>;
        node.set(c, next);
      }
      node = next;
    }
    let value = node.get(LEAF);
    if (value === undefined) node.set(LEAF, value = initial());
    return value;
  }
  get size(): number {
    if (this._size) return this._size;
    this._size = 0;
    const count = (t: Tree<T>): void => {
      for (const k of t.keys()) {
        if (k === LEAF) this._size! += 1;
        else count(t.get(k)!);
      }
    };
    count(this._tree);
    return this._size;
  }
}

type Counts = Map<number, number>;
const createMap = () => new Map();

function weight(q: { fuzzy?: boolean | number }): number {
  if (q.fuzzy) {
    const f = q.fuzzy === true ? 0.5 : q.fuzzy;
    return f * 2;
  }
  return 0;
}

function job(n: number): string {
  const all = new Words<Counts>();
  const words = ["art", "arc", "zen", "zero", "a"];
  for (let i = 0; i < 300; i++) {
    const at = all.fetch(words[(i * (n + 1)) % words.length], createMap);
    at.set(i % 4, (at.get(i % 4) ?? 0) + 1);
  }
  const boosts = words.reduce((all, w) => ({ ...all, [w]: w.length }), {});
  const sum = Object.values(boosts).reduce((a: number, b) => a + (b as number), 0);
  const zen = all.fetch("zen", createMap);
  return [n, all.size, zen.size, zen.get(0) ?? 0, sum, weight({ fuzzy: n % 2 === 0 }), weight({ fuzzy: n })].join(" ");
}

const lock = new Mutex();
let steps = 0;
const jobs = Array.from({ length: 12 }, (_, i) => go(async () => { const line = job(i); await lock.run(() => { steps += line.length; }); return line; }));
for (const j of jobs) console.log(await j);
console.log(steps);
