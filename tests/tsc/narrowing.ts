// What tests and assignments show of a union, along the program's flow.
class N { v: number; next: N | null = null; tag?: string; constructor(v: number) { this.v = v; } }
function sumList(head: N | null): number {
  let s = 0;
  let n = head;
  while (n !== null) { s += n.v; n = n.next; }
  return s;
}
const a = new N(1); a.next = new N(2); a.next.next = new N(3);
console.log(sumList(a), sumList(null));
// Assignments narrow, and undo what a test showed.
function assign(x: number | string | undefined): string {
  if (x === undefined) x = 5;
  if (typeof x === "number") { x = x + 1; x++; x += 2; x = "n" + x; }
  return x + "!" + x.length;
}
console.log(assign(undefined), assign(1), assign("s"));
// Loops: what the body assigns is unknown at the start of a pass.
function loop(): string {
  let x: number | string = 0;
  let out = "";
  for (let i = 0; i < 4; i++) {
    out += typeof x === "number" ? `n${x + 1} ` : `s${x.length} `;
    x = i % 2 === 0 ? "ab" : i;
  }
  return out;
}
console.log(loop());
function until(): number {
  let x: number | undefined;
  let i = 0;
  while (x === undefined) { i++; if (i > 3) x = i * 10; }
  return x + 1;
}
console.log(until());
function broken(): string {
  let x: number | undefined;
  let i = 0;
  while (x === undefined) { i++; if (i > 3) break; }
  return `${x}`;
}
console.log(broken());
// Both arms, one arm that leaves, and joined arms.
function join(c: number): string {
  let x: number | string | undefined;
  if (c === 0) x = 1; else if (c === 1) x = "one"; else return "left";
  return typeof x === "string" ? x.length + "s" : `${x + 0.5}`;
}
console.log(join(0), join(1), join(2));
// Fields.
function field(n: N): string {
  if (n.tag === undefined) { n.tag = "t" + n.v; }
  const before = n.tag.length;
  n.tag = undefined;
  return `${before} ${n.tag} ${n.next?.v}`;
}
console.log(field(a), field(new N(100)));
class Holder {
  item: number | string | null = null;
  set(x: number | string | null): void { this.item = x; }
  show(): string {
    if (this.item === null) return "null";
    if (typeof this.item === "string") return this.item + this.item.length;
    this.item++;
    return `${this.item * 2}`;
  }
}
const h = new Holder(); console.log(h.show()); h.set("ab"); console.log(h.show()); h.set(4); console.log(h.show());
// Two objects of a class: a store to one field may be to the other's.
function alias(p: N, q: N): string {
  if (p.tag !== undefined) { q.tag = undefined; return `${p.tag}`; }
  return "none";
}
const t = new N(1); t.tag = "x"; console.log(alias(t, t));
// try, catch and finally.
function tries(fail: boolean): string {
  let x: number | string | undefined;
  try { x = 1; if (fail) throw new Error("e"); x = "done"; } catch (e) { return `caught ${x}`; } finally { console.log(typeof x); }
  return x + x.length;
}
console.log(tries(false), tries(true));
// Closures.
function closures(x: number | undefined, y: number | undefined): number {
  if (x === undefined) return -1;
  const f = (): number => x + 1;
  let calls = 0;
  const g = (): void => { calls++; y = undefined; };
  if (y !== undefined) { calls += y; }
  g();
  return f() + calls + (y ?? 100);
}
console.log(closures(1, 2), closures(undefined, 1));
// switch, labels and conditions.
function sw(x: number | string | undefined): string {
  switch (typeof x) {
    case "number": x = x + 1; break;
    case "string": return x.length + "";
    default: x = "none";
  }
  return `${x}`;
}
console.log(sw(1), sw("abc"), sw(undefined));
function cond(x: string | undefined, y: number | undefined): number {
  return x && y ? x.length + y : (y ?? 0) || (x !== undefined && x.length > 0 ? 7 : 8);
}
console.log(cond("ab", 1), cond("ab", 0), cond(undefined, undefined), cond("", 5));
let top: number | string = 1;
function change(): void { top = "changed"; }
change();
console.log(typeof top === "string" ? top + "!" : top);
let m: number | undefined;
do { m = (m ?? 0) + 1; } while (m < 3);
console.log(m);
outer: for (const v of [1, 2, 3]) { let w: number | undefined; if (v === 2) w = v; if (w === undefined) continue outer; console.log(w + v); }
// The body of a loop may undo what its test showed, before the update runs.
function undone(): string {
  let out = "";
  let n: N | null | undefined = a;
  for (; n !== undefined && n !== null; n = n?.next) { out += n.v; if (n.v === 2) n = undefined; }
  let k: number | string = 1;
  for (let i = 0; typeof k === "number"; k = typeof k === "string" ? k : k + 1) { i++; if (i > 2) { k = "end"; continue; } out += k; }
  return out + k;
}
console.log(undone());
// Tests that build on each other through fields, and truthiness.
class Opt { inner?: Opt; tag?: string; }
function deep(o: Opt | undefined): string {
  if (o && o.inner && o.inner.tag) return o.inner.tag + o.inner.tag.length;
  if (!o) return "nothing";
  if (o.inner !== undefined && o.inner.inner === undefined && o.tag !== undefined) return o.tag + `${o.inner.tag}`;
  return o.tag || "no tag";
}
const o1 = new Opt(); console.log(deep(undefined), deep(o1));
o1.tag = "A"; o1.inner = new Opt(); console.log(deep(o1));
o1.inner.tag = "bc"; console.log(deep(o1));
function resets(x: number | undefined): string {
  if (x !== undefined && (x = undefined) === undefined) return `${x}`;
  return "was undefined";
}
console.log(resets(1), resets(undefined));
