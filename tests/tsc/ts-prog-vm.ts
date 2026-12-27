// Matrices, a tiny VM, an LRU cache, a trie and a CSV reader.
type Vec = readonly number[]; type Mat = readonly Vec[];
const mul = (a: Mat, b: Mat): number[][] => a.map((r) => b[0].map((_, j) => r.reduce((s, v, k) => s + v * b[k][j], 0)));
const pow = (m: Mat, n: number): Mat => n === 1 ? m : n % 2 ? mul(m, pow(m, n - 1)) : pow(mul(m, m), n / 2);
console.log(pow([[1, 1], [1, 0]], 30)[0][1], mul([[1, 2, 3]], [[1], [2], [3]]));
const Op = { Push: 0, Add: 1, Mul: 2, Jnz: 3, Dup: 4, Dec: 5, Swap: 6, Halt: 7 } as const;
type OpCode = (typeof Op)[keyof typeof Op];
type Ins = [op: OpCode, arg?: number];
function exec(code: Ins[], stack: number[] = []): number[] {
  for (let pc = 0; pc < code.length; pc++) {
    const [op, arg = 0] = code[pc];
    switch (op) {
      case Op.Push: stack.push(arg); break;
      case Op.Add: stack.push(stack.pop()! + stack.pop()!); break;
      case Op.Mul: { const b = stack.pop()!, a = stack.pop()!; stack.push(a * b); break; }
      case Op.Dup: stack.push(stack[stack.length - 1 - arg]); break;
      case Op.Dec: stack[stack.length - 1]--; break;
      case Op.Swap: { const n = stack.length; [stack[n - 1], stack[n - 2]] = [stack[n - 2], stack[n - 1]]; break; }
      case Op.Jnz: if (stack[stack.length - 1] !== 0) pc = arg - 1; break;
      case Op.Halt: return stack;
    }
  }
  return stack;
}
console.log(exec([[Op.Push, 1], [Op.Push, 5], [Op.Swap], [Op.Dup, 1], [Op.Mul], [Op.Swap], [Op.Dec], [Op.Jnz, 2], [Op.Halt]]));
class LRU<K, V> { #m = new Map<K, V>(); readonly max: number; constructor(max: number) { this.max = max; }
  get(k: K): V | undefined { const v = this.#m.get(k); if (v !== undefined) { this.#m.delete(k); this.#m.set(k, v); } return v; }
  set(k: K, v: V): this { this.#m.delete(k); this.#m.set(k, v); if (this.#m.size > this.max) { const { value } = this.#m.keys().next(); if (value !== undefined) this.#m.delete(value); } return this; }
  [Symbol.iterator]() { return this.#m[Symbol.iterator](); } }
const lru = new LRU<string, number>(2).set("a", 1).set("b", 2); lru.get("a"); lru.set("c", 3); console.log([...lru], lru.get("b"));
interface TrieNode { end: boolean; kids: Map<string, TrieNode> }
class Trie { root: TrieNode = { end: false, kids: new Map() };
  insert(w: string) { let n = this.root; for (const ch of w) { let k = n.kids.get(ch); if (!k) n.kids.set(ch, (k = { end: false, kids: new Map() })); n = k; } n.end = true; }
  *words(prefix = ""): Generator<string> { let n: TrieNode | undefined = this.root; for (const ch of prefix) { n = n.kids.get(ch); if (!n) return; } yield* this.#walk(n, prefix); }
  *#walk(n: TrieNode, at: string): Generator<string> { if (n.end) yield at; for (const [ch, k] of [...n.kids].sort(([a], [b]) => a < b ? -1 : 1)) yield* this.#walk(k, at + ch); } }
const t = new Trie(); ["car", "cat", "dog", "ca", "cart"].forEach((w) => t.insert(w)); console.log([...t.words("ca")], [...t.words()].length, [...t.words("x")]);
function* csv(text: string): Generator<string[]> { let row: string[] = [], cell = "", quoted = false;
  for (let i = 0; i < text.length; i++) { const ch = text[i];
    if (quoted) { if (ch === '"' && text[i + 1] === '"') { cell += '"'; i++; } else if (ch === '"') quoted = false; else cell += ch; }
    else if (ch === '"') quoted = true; else if (ch === ",") { row.push(cell); cell = ""; } else if (ch === "\n") { row.push(cell); yield row; row = []; cell = ""; } else cell += ch; }
  if (cell || row.length) yield [...row, cell]; }
const [head, ...rows] = csv('id,name,"no,te"\n1,"Ann ""A""",x\n2,Bob,'); const recs = rows.map((r) => Object.fromEntries(head.map((h, i) => [h, r[i]]))); console.log(recs);
const by = <T, K extends keyof T>(k: K, dir: 1 | -1 = 1) => (a: T, b: T) => (a[k] < b[k] ? -1 : a[k] > b[k] ? 1 : 0) * dir;
const ps = [{ n: "b", v: 2 }, { n: "a", v: 2 }, { n: "c", v: 1 }]; console.log([...ps].sort(by("v")).map((p) => p.n), [...ps].sort(by("n", -1)).map((p) => p.n));
console.log(Object.entries(Object.groupBy(ps, (p) => (p.v > 1 ? "big" : "small"))).map(([k, v]) => k + v!.length), new Set([1, 2]).union(new Set([3])).size, [1, [2, [3, [4]]]].flat(Infinity));
