import { Channel, go } from "greent:threads";

// Text search with an index, an LCS diff and k-means, each split over threads.
interface Doc { readonly id: number; readonly words: readonly string[] }
type Posting = Map<string, Map<number, number>>;
const docs: Doc[] = ["the quick brown fox", "the lazy dog and the fox", "quick quick slow", "a brown dog"].map((t, id) => ({ id, words: t.split(" ") }));
const index = (part: readonly Doc[]): Posting => {
  const m: Posting = new Map();
  for (const { id, words } of part) for (const w of words) {
    const at = m.get(w) ?? new Map<number, number>();
    at.set(id, (at.get(id) ?? 0) + 1);
    m.set(w, at);
  }
  return m;
};
const merge = (a: Posting, b: Posting) => { for (const [w, at] of b) { const to = a.get(w); if (to) for (const [d, n] of at) to.set(d, (to.get(d) ?? 0) + n); else a.set(w, at); } return a; };
const halves = [docs.slice(0, 2), docs.slice(2)] as const;
const all = (await Promise.all(halves.map((h) => go(async () => index(h))))).reduce(merge);
const search = (q: string) => {
  const score = new Map<number, number>();
  for (const w of q.split(" ")) {
    const at = all.get(w);
    if (!at) continue;
    const idf = Math.log(1 + docs.length / at.size);
    for (const [d, n] of at) score.set(d, (score.get(d) ?? 0) + (n / docs[d]!.words.length) * idf);
  }
  return [...score].sort(([a, x], [b, y]) => y - x || a - b).map(([d, s]) => `${d}:${s.toFixed(3)}`);
};
console.log(all.size, search("quick fox"), search("dog"), search("cat"));

type Edit = { op: "=" | "+" | "-"; line: string };
const diff = (a: string[], b: string[]): Edit[] => {
  const t = Array.from({ length: a.length + 1 }, () => new Uint16Array(b.length + 1));
  for (let i = a.length - 1; i >= 0; i--) for (let j = b.length - 1; j >= 0; j--) t[i]![j] = a[i] === b[j] ? t[i + 1]![j + 1]! + 1 : Math.max(t[i + 1]![j]!, t[i]![j + 1]!);
  const out: Edit[] = [];
  let [i, j] = [0, 0];
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) { out.push({ op: "=", line: a[i]! }); i++; j++; }
    else if (j < b.length && (i >= a.length || t[i]![j + 1]! > t[i + 1]![j]!)) out.push({ op: "+", line: b[j++]! });
    else out.push({ op: "-", line: a[i++]! });
  }
  return out;
};
const pairs: [string, string][] = [["a b c d", "a c d e"], ["x", "x"], ["", "p q"]];
const diffs = await Promise.all(pairs.map(([x, y]) => go(async () => diff(x.split(" ").filter(Boolean), y.split(" ").filter(Boolean)))));
for (const d of diffs) console.log(d.map(({ op, line }) => op + line).join(" "), Object.entries(Object.groupBy(d, (e) => e.op)).map(([k, v]) => k + v!.length).join());

type Pt = readonly [x: number, y: number];
const pts: Pt[] = Array.from({ length: 60 }, (_, i) => [(i % 3) * 10 + ((i * 7) % 5) / 5, (i % 3) * 5 + ((i * 11) % 7) / 7] as const);
let centers: Pt[] = [pts[0]!, pts[1]!, pts[2]!];
const jobs = new Channel<{ part: Pt[]; centers: Pt[] }>(2), sums = new Channel<Float64Array>(2);
const workers = Array.from({ length: 3 }, () => go(async () => {
  for (let r = await jobs.recv(); !r.done; r = await jobs.recv()) {
    const { part, centers } = r.value, s = new Float64Array(centers.length * 3);
    for (const [x, y] of part) {
      const [k] = centers.map(([cx, cy], i) => [i, (x - cx) ** 2 + (y - cy) ** 2] as const).reduce((a, b) => (b[1] < a[1] ? b : a));
      s[k * 3]! += x; s[k * 3 + 1]! += y; s[k * 3 + 2]!++;
    }
    await sums.send(s);
  }
}));
for (let round = 0; round < 5; round++) {
  const parts = [0, 20, 40].map((i) => pts.slice(i, i + 20));
  const sending = go(async () => { for (const part of parts) await jobs.send({ part, centers }); });
  const total = new Float64Array(9);
  for (const _ of parts) (await sums.recv()).value!.forEach((v, i) => { total[i]! += v; });
  await sending;
  centers = centers.map((_, i): Pt => [total[i * 3]! / total[i * 3 + 2]!, total[i * 3 + 1]! / total[i * 3 + 2]!]);
}
jobs.close();
await Promise.all(workers);
console.log(centers.map((c) => c.map((v) => v.toFixed(2)).join("/")));
