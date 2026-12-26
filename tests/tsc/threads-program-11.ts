// A log analyser: chunks parsed on many threads, partial results merged, top lists and percentiles.
import { go, Channel } from "greent:threads";
type Level = "info" | "warn" | "error"; interface Entry { at: Date; level: Level; path: string; ms: number }
const LINE = /^\[(?<at>[^\]]+)\] (?<level>\w+) (?<path>\/\S*) (?<ms>\d+)ms$/;
const lines = Array.from({ length: 600 }, (_, i) => `[2024-01-${String((i % 28) + 1).padStart(2, "0")}T00:00:00.000Z] ${(["info", "warn", "error"] as const)[i % 7 === 0 ? 2 : i % 5 === 0 ? 1 : 0]} /${["a", "b/c", "d"][i % 3]} ${(i * 7919) % 500}ms`); lines[17] = "broken";
const parse = (s: string): Entry | null => { const g = LINE.exec(s)?.groups; return g ? { at: new Date(g.at), level: g.level as Level, path: g.path, ms: +g.ms } : null; };
interface Summary { count: Record<Level, number>; paths: Map<string, number[]>; bad: number }
const empty = (): Summary => ({ count: { info: 0, warn: 0, error: 0 }, paths: new Map(), bad: 0 });
const summarize = (part: readonly string[]): Summary => { const s = empty(); for (const l of part) { const e = parse(l); if (!e) { s.bad++; continue; } s.count[e.level]++; const old = s.paths.get(e.path); if (old) old.push(e.ms); else s.paths.set(e.path, [e.ms]); } return s; };
const merge = (a: Summary, b: Summary): Summary => { for (const k of Object.keys(b.count) as Level[]) a.count[k] += b.count[k]; for (const [p, ms] of b.paths) a.paths.set(p, [...(a.paths.get(p) ?? []), ...ms]); a.bad += b.bad; return a; };
function* chunks<T>(xs: readonly T[], n: number): Generator<readonly T[]> { for (let i = 0; i < xs.length; i += n) yield xs.slice(i, i + n); }
const parts = await Promise.all([...chunks(lines, 100)].map((c) => go(() => summarize(c)))); const all = parts.reduce(merge, empty());
const pct = (xs: number[], p: number) => xs[Math.min(xs.length - 1, Math.floor(xs.length * p))];
console.log(all.count, all.bad); for (const [path, ms] of [...all.paths].sort(([a], [b]) => (a < b ? -1 : 1))) { const s = ms.toSorted((a, b) => a - b); console.log(path.padEnd(6), s.length, [0.5, 0.9, 0.99].map((p) => pct(s, p)).join("/")); }
const ch = new Channel<Entry>(8); const feed = go(async () => { for (const l of lines) { const e = parse(l); if (e && e.level === "error") await ch.send(e); } ch.close(); }); let slow: Entry | undefined; for await (const e of ch) if (!slow || e.ms > slow.ms) slow = e; await feed; console.log(slow?.path, slow?.ms, slow?.at.toISOString());
