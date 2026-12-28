// An index of words built by threads that share one Map, resources that each
// thread disposes of, and bytes decoded in parts by several threads.
import { go, Mutex } from "greent:threads";

let open = 0, closed = 0;
const lock = new Mutex();
class Handle {
  readonly n: number;
  constructor(n: number) { this.n = n; }
  [Symbol.dispose]() { lock.run(() => { closed++; }); }
}

const index = new Map<string, Map<number, number>>();
const encoder = new TextEncoder();
const texts = Array.from({ length: 12 }, (_, i) => Array.from({ length: 400 }, (_, j) => ["été", "日本", "😀", "plain"][(i * j + j) % 4] + (j % 5)).join(" "));

async function main() {
  await Promise.all(texts.map((text, i) => go(() => {
    using stack = new DisposableStack();
    const h = stack.use(new Handle(i));
    stack.defer(() => lock.run(() => { closed++; }));
    lock.run(() => { open++; });
    const bytes = encoder.encode(text), size = 3 + (i % 5), d = new TextDecoder("utf-8", { fatal: true });
    let back = "";
    for (let at = 0; at < bytes.length; at += size) back += d.decode(bytes.subarray(at, at + size), { stream: true });
    back += d.decode();
    if (back !== text) throw new Error("text " + h.n);
    const mine = new Map<string, number>();
    for (const w of back.split(" ")) mine.set(w, mine.getOrInsert(w, 0) + 1);
    lock.run(() => { for (const [w, n] of mine) index.getOrInsertComputed(w, () => new Map()).set(h.n, n); });
  })));
  console.log(open, closed, index.size);
  const all = [...index].map(([w, m]) => [w, m.size, [...m.values()].reduce((a, b) => a + b, 0)] as const);
  all.sort((a, b) => b[2] - a[2] || (a[0] < b[0] ? -1 : 1));
  console.log(all);
  const hex = await Promise.all(texts.slice(0, 4).map((t) => go(() => encoder.encode(t.slice(0, 6)).toHex())));
  console.log(hex, hex.map((h) => new TextDecoder().decode(Uint8Array.fromHex(h))));
}
await main();
