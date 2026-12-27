// Map-reduce over text with typed stages, and an inverted index with ranked search.
import { go, Channel } from "greent:threads";
type Doc = { id: number; title: string; body: string }; type Posting = { doc: number; tf: number }; type Index = Map<string, Posting[]>;
const words = "alpha beta gamma delta stream thread green wasm heap stack value type".split(" ");
const docs: Doc[] = Array.from({ length: 60 }, (_, id) => ({ id, title: `Doc ${id}`, body: Array.from({ length: 20 + (id % 7) }, (_, i) => words[(id * 31 + i * i * 7) % words.length]).join(" ") }));
const tokenize = (s: string) => s.toLowerCase().match(/[a-z]+/g) ?? [];
function mapDoc({ id, title, body }: Doc): Index { const m: Index = new Map(); for (const w of [...tokenize(title), ...tokenize(body)]) { const ps = m.get(w); if (ps) ps[0].tf++; else m.set(w, [{ doc: id, tf: 1 }]); } return m; }
const mergeInto = (to: Index, from: Index): Index => { for (const [w, ps] of from) to.set(w, (to.get(w) ?? []).concat(ps)); return to; };
const work = new Channel<Doc>(4), out = new Channel<Index>(4);
const workers = Array.from({ length: 5 }, () => go(async () => { let local: Index = new Map(), n = 0; for await (const d of work) { mergeInto(local, mapDoc(d)); if (++n % 6 === 0) { await out.send(local); local = new Map(); } } if (local.size) await out.send(local); return n; }));
const feeding = go(async () => { for (const d of docs) await work.send(d); work.close(); }); const closing = Promise.all([feeding, ...workers]).then(([, ...ns]) => { out.close(); return ns.reduce((a, b) => a + (b ?? 0), 0); });
const index: Index = new Map(); for await (const part of out) mergeInto(index, part); console.log(await closing, index.size);
for (const ps of index.values()) ps.sort((a, b) => a.doc - b.doc);
const idf = (w: string) => Math.log(1 + docs.length / (index.get(w)?.length ?? Infinity));
function search(q: string, limit = 3) { const scores = new Map<number, number>(); for (const w of new Set(tokenize(q))) for (const { doc, tf } of index.get(w) ?? []) scores.set(doc, (scores.get(doc) ?? 0) + Math.sqrt(tf) * idf(w)); return [...scores].sort(([a, x], [b, y]) => y - x || a - b).slice(0, limit).map(([doc, s]) => `${docs[doc].title}:${s.toFixed(3)}`); }
for (const [q, r] of await Promise.all(["green thread", "wasm", "nothing", "Heap stack VALUE"].map((q) => go(() => [q, search(q)] as const)))) console.log(q.padEnd(18), r);
