function bench(name: string, f: () => number): void {
  let best = 1e18;
  let r = 0;
  for (let w = 0; w < 4; w++) {
    let n = 0;
    let t = 0;
    const t0 = performance.now();
    do {
      r = f();
      n++;
      t = performance.now() - t0;
    } while (t < 50);
    best = Math.min(best, (t * 1000) / n);
  }
  console.log("R " + name + " " + best + " " + r);
}
// A tokenizer, a parser and an evaluator of expressions.
interface Expr { eval(env: Map<string, number>): number; }
class Num implements Expr { constructor(v: number) { this.v = v; } v: number; eval(env: Map<string, number>): number { return this.v; } }
class Var implements Expr { constructor(n: string) { this.n = n; } n: string; eval(env: Map<string, number>): number { return env.get(this.n) ?? 0; } }
class Bin implements Expr {
  op: string; a: Expr; b: Expr;
  constructor(op: string, a: Expr, b: Expr) { this.op = op; this.a = a; this.b = b; }
  eval(env: Map<string, number>): number {
    const x = this.a.eval(env);
    const y = this.b.eval(env);
    switch (this.op) { case "+": return x + y; case "-": return x - y; case "*": return x * y; default: return x / y; }
  }
}
class Parser {
  src: string; pos: number = 0;
  constructor(s: string) { this.src = s; }
  peek(): string { return this.pos < this.src.length ? this.src[this.pos] : ""; }
  skip(): void { while (this.peek() === " ") this.pos++; }
  isDigit(c: string): boolean { return c >= "0" && c <= "9"; }
  primary(): Expr {
    this.skip();
    const c = this.peek();
    if (c === "(") { this.pos++; const e = this.sum(); this.skip(); this.pos++; return e; }
    const start = this.pos;
    if (this.isDigit(c)) { while (this.isDigit(this.peek())) this.pos++; return new Num(Number(this.src.slice(start, this.pos))); }
    while (this.peek() >= "a" && this.peek() <= "z") this.pos++;
    return new Var(this.src.slice(start, this.pos));
  }
  product(): Expr { let e = this.primary(); for (;;) { this.skip(); const c = this.peek(); if (c !== "*" && c !== "/") return e; this.pos++; e = new Bin(c, e, this.primary()); } }
  sum(): Expr { let e = this.product(); for (;;) { this.skip(); const c = this.peek(); if (c !== "+" && c !== "-") return e; this.pos++; e = new Bin(c, e, this.product()); } }
}
const text = "(a + 3) * (b - 12) + c * (a + b * (c - 7)) / 5 + foo * (bar + 11) - a * b * c";
const env = new Map<string, number>([["a", 5], ["b", 20], ["c", 9], ["foo", 2], ["bar", 4]]);
bench("parse", () => { let n = 0; for (let i = 0; i < 20; i++) n += new Parser(text).sum().eval(env); return n; });
const tree = new Parser(text).sum();
bench("eval", () => { let n = 0; for (let i = 0; i < 100; i++) n += tree.eval(env); return n; });
bench("closures", () => { const a: number[] = []; for (let i = 0; i < 1000; i++) a.push(i); return a.map((x) => x * 2).filter((x) => x % 3 === 0).reduce((s, x) => s + x, 0); });
interface P { id: number; name: string; score: number; }
const people: P[] = [];
for (let i = 0; i < 1000; i++) people.push({ id: i, name: "n" + ((i * 7919) % 1000), score: (i * 31) % 97 });
bench("sort", () => { const c = people.slice(); c.sort((x, y) => x.score - y.score || x.id - y.id); return c[500].id; });
bench("sortstr", () => { const c = people.map((p) => p.name); c.sort(); return c[10].length; });
bench("group", () => { const m = new Map<number, P[]>(); for (const p of people) { const l = m.get(p.score); if (l) l.push(p); else m.set(p.score, [p]); } let n = 0; for (const [k, v] of m) n += k * v.length; return n; });
class V3 { x: number; y: number; z: number; constructor(x: number, y: number, z: number) { this.x = x; this.y = y; this.z = z; }
  add(o: V3): V3 { return new V3(this.x + o.x, this.y + o.y, this.z + o.z); } sub(o: V3): V3 { return new V3(this.x - o.x, this.y - o.y, this.z - o.z); }
  scale(k: number): V3 { return new V3(this.x * k, this.y * k, this.z * k); } dot(o: V3): number { return this.x * o.x + this.y * o.y + this.z * o.z; }
  norm(): V3 { return this.scale(1 / Math.sqrt(this.dot(this))); } }
class Sphere { c: V3; r: number; constructor(c: V3, r: number) { this.c = c; this.r = r; }
  hit(o: V3, d: V3): number { const l = this.c.sub(o); const t = l.dot(d); const q = l.dot(l) - t * t; return q > this.r * this.r ? -1 : t - Math.sqrt(this.r * this.r - q); } }
const scene = [new Sphere(new V3(0, 0, 5), 1), new Sphere(new V3(1, 1, 7), 2), new Sphere(new V3(-2, 0, 6), 1)];
bench("rays", () => { let n = 0; const o = new V3(0, 0, 0); for (let y = -20; y < 20; y++) for (let x = -20; x < 20; x++) { const d = new V3(x / 20, y / 20, 1).norm(); for (const s of scene) { const t = s.hit(o, d); if (t > 0) n += o.add(d.scale(t)).z; } } return Math.round(n); });
bench("strings", () => { let s = ""; for (let i = 0; i < 500; i++) s += i.toString(16) + ","; const p = s.split(","); return p.join("-").length + s.indexOf("1ff"); });
bench("json", () => { const s = JSON.stringify(people.slice(0, 100)); return (JSON.parse(s) as P[]).length; });
class Node1 { key: number; left: Node1 | null = null; right: Node1 | null = null; constructor(k: number) { this.key = k; } }
class Tree1 { root: Node1 | null = null; size: number = 0;
  insert(k: number): void { if (this.root === null) { this.root = new Node1(k); this.size++; return; } let n = this.root; for (;;) { if (k === n.key) return; if (k < n.key) { if (n.left === null) { n.left = new Node1(k); this.size++; return; } n = n.left; } else { if (n.right === null) { n.right = new Node1(k); this.size++; return; } n = n.right; } } } }
bench("bst", () => { const t = new Tree1(); let x = 1; for (let i = 0; i < 2000; i++) { x = (x * 1103515245 + 12345) % 2147483648; t.insert(x); } return t.size; });
function* gen(n: number): Generator<number> { for (let i = 0; i < n; i++) yield i; }
bench("iter", () => { let s = 0; for (const x of gen(300)) s += x; for (const [i, v] of people.entries()) s += i + v.score; const { id, ...rest } = people[3]; return s + id + rest.score; });
bench("matrix", () => { const n = 24; const a: number[][] = []; for (let i = 0; i < n; i++) { a.push([]); for (let j = 0; j < n; j++) a[i].push(i + j); } let t = 0; for (let i = 0; i < n; i++) for (let j = 0; j < n; j++) { let s = 0; for (let k = 0; k < n; k++) s += a[i][k] * a[k][j]; t += s; } return t; });
