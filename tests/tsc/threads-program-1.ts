// A worker pool with a queue: parse, count and merge word counts in parallel.
import { go } from "greent:threads";
type Counts = Map<string, number>; const texts = Array.from({ length: 200 }, (_, i) => `the ${i % 7} quick ${i % 3 ? "fox" : "dog"} the end`.repeat(5));
const count = (s: string): Counts => { const m: Counts = new Map(); for (const w of s.split(/\s+/)) m.set(w, (m.get(w) ?? 0) + 1); return m; };
const merge = (a: Counts, b: Counts): Counts => { for (const [k, v] of b) a.set(k, (a.get(k) ?? 0) + v); return a; };
const parts = await Promise.all(Array.from({ length: 8 }, (_, t) => go(() => texts.filter((_, i) => i % 8 === t).map(count).reduce(merge, new Map()))));
const total = parts.reduce(merge, new Map<string, number>()); const want = texts.map(count).reduce(merge, new Map<string, number>());
console.log([...total].sort(([a], [b]) => a < b ? -1 : 1), total.size === want.size && [...want].every(([k, v]) => total.get(k) === v));
