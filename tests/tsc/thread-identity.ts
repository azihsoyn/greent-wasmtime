import { go } from "greent:threads";

class Key { constructor(public n: number) {} }

// Four threads use the same objects as keys, each in a Map of its own.
async function round(objects: Key[], lists: number[][]): Promise<number> {
  const work = () => {
    const m = new Map<Key, number>();
    const l = new Map<number[], number>();
    for (let i = 0; i < objects.length; i++) { m.set(objects[i], i); l.set(lists[i], i); }
    let lost = 0;
    for (let i = 0; i < objects.length; i++) {
      if (m.get(objects[i]) !== i) lost++;
      if (l.get(lists[i]) !== i) lost++;
    }
    return lost;
  };
  const all = await Promise.all([go(work), go(work), go(work), go(work)]);
  return all[0] + all[1] + all[2] + all[3];
}

let lost = 0;
for (let r = 0; r < 200; r++) {
  const objects: Key[] = [];
  const lists: number[][] = [];
  for (let i = 0; i < 500; i++) { objects.push(new Key(i)); lists.push([i]); }
  lost += await round(objects, lists);
}
console.log("lost", lost);
const a = Symbol.for("x");
const b = await go(() => Symbol.for("x"));
console.log(a === b, Symbol.keyFor(b));
const s = Symbol("own");
const t = await go(() => { const o: any = { [s]: 5 }; return o; });
console.log(t[s]);
const all = await Promise.all([1, 2, 3, 4].map((i) => go(() => Symbol.for("later"))));
console.log(all.every((x) => x === all[0]));
let same = 0;
for (let r = 0; r < 200; r++) {
  const f = () => { let last: symbol = Symbol.for("k"); for (let i = 0; i < 20; i++) last = Symbol.for("k" + r + "." + i); return last; };
  const [x, y, z] = await Promise.all([go(f), go(f), go(f)]);
  if (x === y && y === z) same++;
}
console.log("same", same);
