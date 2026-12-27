// Casts of JSON values, `R | Promise<R>`, and hashes made by several threads.
import { createHash } from "node:crypto";
import { go } from "greent:threads";

type Json = string | number | boolean | null | Json[] | { [k: string]: Json };
const list = (x: Json) => (x as { list: Json[] }).list.length;
console.log(list({ list: [1, "x"] }));
const as = <T extends Json>(x: Json | undefined) => x as T | undefined;
console.log(as<number>(3), as<{ a: Json[] }>({ a: [1] })?.a.length, as<{ a: Json[] }>(undefined)?.a);
const names = (x: Json) => (x as { n: string }[]).map((y) => y.n);
console.log(names([{ n: "a" }, { n: "b" }]));
const equal = (a: Json, b: Json): boolean => {
  if (a === b) return true;
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((k) => k in b && equal((a as Record<string, Json>)[k]!, (b as Record<string, Json>)[k]!));
};
console.log(equal({ a: [1, { b: null }] }, { a: [1, { b: null }] }), equal([1, 2], [1, 3]), equal([1], { 0: 1 }));

const each = async <T, R>(xs: readonly T[], f: (x: T) => R | Promise<R>): Promise<R[]> => {
  const out: R[] = [];
  for (const x of xs) out.push(await f(x));
  return out;
};
const counts = await each(["a b a", "b"], (l) => l.split(" ").reduce((m, w) => m.set(w, (m.get(w) ?? 0) + 1), new Map<string, number>()));
console.log(counts);

const hashes = await Promise.all(
  Array.from({ length: 6 }, () => go(() => createHash("sha256").update("abc").digest("hex") + createHash("md5").update("abc").digest("hex"))),
);
console.log(new Set(hashes).size, hashes[0]);
const tree: Json = { a: { b: 1 } };
const inner = (tree as { [k: string]: Json })["a"] as { [k: string]: Json };
inner["b"] = [2];
inner["c"] = null;
console.log(JSON.stringify(tree));
