// Threads that hash, compare and count the same strings, some of them still
// joined of parts, and texts hashed with `(h * 31 + code) | 0`.
import { go, Mutex } from "greent:threads";

const keys = Array.from({ length: 300 }, (_, i) => "key" + (i * 7919) % 300);
const joined = keys.map((k) => k.slice(0, 2) + k.slice(2));
const known = new Map<string, number>(keys.map((k, i) => [k, i]));
const total = new Map<string, number>();
const lock = new Mutex();

function hash(s: string): number {
  let h = 0;
  for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0;
  return h;
}

async function count(id: number): Promise<[number, number, number]> {
  const own = new Map<string, number>();
  let found = 0, same = 0, h = 0;
  for (let r = 0; r < 60; r++) {
    for (let i = 0; i < keys.length; i++) {
      const w = joined[(i * 7 + id) % keys.length];
      own.set(w, (own.get(w) ?? 0) + 1);
      if (known.has(w)) found += known.get(w)!;
      if (w === keys[(i * 7 + id) % keys.length]) same++;
      h = (h * 33 + hash(w)) | 0;
    }
  }
  await lock.run(() => {
    for (const [k, n] of own) total.set(k, (total.get(k) ?? 0) + n);
  });
  return [found, same, h];
}

async function main() {
  const got = await Promise.all(Array.from({ length: 6 }, (_, id) => go(() => count(id))));
  console.log(got.map((g) => [g[0], g[1]]), new Set(got.map((g) => g[2])).size);
  console.log(total.size, [...total.values()].every((n) => n === 360), hash(joined.join("")));
}
await main();
