import { go } from "greent:threads";
const L = /^(?<at>\d+) (?<ms>\d+)ms$/; const parse = (s: string): { ms: number; at: string } | null => { const g = L.exec(s)?.groups; return g ? { ms: +g.ms, at: g.at } : null; };
const ls = Array.from({ length: 50 }, (_, i) => `${i} ${i * 2}ms`); const r = await Promise.all([0, 1, 2, 3].map(() => go(() => { let t = 0; for (const l of ls) t += parse(l)!.ms; return t; }))); console.log(r);
