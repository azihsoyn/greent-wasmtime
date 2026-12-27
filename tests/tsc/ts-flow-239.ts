// Objects that begin empty in classes and generic functions, and tables of functions that take their types from a constraint.
const copy = <T extends object>(src: T): T => { const out = {} as T; for (const k in src) out[k] = src[k]; return out; };
console.log(copy({ a: 1, b: "x" }));
const build = <T extends object>(set: (t: T) => void): T => { const t = {} as T; set(t); return t; };
console.log(build<{ a: number; b: string }>(t => { t.a = 1; t.b = "q"; }));
const pick = <T extends object, K extends keyof T>(o: T, ks: K[]): Pick<T, K> => { const out = {} as Pick<T, K>; for (const k of ks) out[k] = o[k]; return out; };
console.log(pick({ a: 1, b: "x", c: true }, ["c", "a"]));
const mapValues = <T extends object, R>(o: T, f: (v: T[keyof T], k: keyof T) => R) => { const out = {} as { [K in keyof T]: R }; for (const k of Object.keys(o) as (keyof T)[]) out[k] = f(o[k], k); return out; };
console.log(mapValues({ a: 1, b: 2 }, v => v * 2), mapValues({ a: "x" }, (v, k) => [v, k]));
interface ListNode { v: number; next: ListNode | null }
const list = (vs: number[]): ListNode | null => { let head: ListNode | null = null; for (const v of vs.toReversed()) { const n = {} as ListNode; n.v = v; n.next = head; head = n; } return head; };
let sum = 0; for (let n = list([1, 2, 3]); n; n = n.next) sum += n.v; console.log(sum, list([4]), {} as ListNode, ({} as ListNode).next === undefined);
interface Tree { v: number; left?: Tree; right?: Tree }
const leaf = (v: number) => { const n = {} as Tree; n.v = v; return n; }; const tree = leaf(1); tree.left = leaf(2); console.log(tree, tree.right?.v, tree.left.v);
interface Opts { port: number; host: string; tls: { cert: string; key: string } }
const merge = (a: Opts, b: Partial<Opts>): Opts => ({ ...a, ...b });
console.log(merge({ port: 1, host: "h", tls: { cert: "c", key: "k" } }, { port: 2 }), merge({} as Opts, { host: "q" }));
class Stats { private cache = {} as { hits: number; last: string }; hit(s: string) { this.cache.hits = (this.cache.hits ?? 0) + 1; this.cache.last = s; return this; } get now() { return this.cache; } }
console.log(new Stats().now, new Stats().hit("a").hit("b").now);
class Fields<T extends Record<string, (s: string) => any>> { readonly p: T; constructor(p: T) { this.p = p; } run(s: string) { const out = {} as { [K in keyof T]: ReturnType<T[K]> }; for (const k in this.p) out[k] = this.p[k](s); return out; } }
console.log(new Fields({ n: (s) => Number(s), l: (s: string) => s.length }).run("42"));
const each = <T extends Record<string, (s: string) => any>>(p: T) => Object.keys(p).map(k => p[k]("ab"));
console.log(each({ n: (s) => s.length, u: s => s.toUpperCase() }));
class Machine<S, A extends Record<string, (s: S, n: number) => S>> { state: S; readonly acts: A; constructor(s: S, acts: A) { this.state = s; this.acts = acts; } go(k: keyof A, n: number) { this.state = this.acts[k](this.state, n); return this; } }
console.log(new Machine(1, { add: (s, n) => s + n, mul: (s, n) => s * n }).go("add", 2).go("mul", 5).state);
type El = { t: string }; type Kid = El | string | null | El[];
function el(a: string, ...k: Kid[]): El; function el(a: number, ...k: Kid[]): El;
function el(a: string | number, ...k: Kid[]): El { return { t: a + ":" + k.flat().map(x => (typeof x === "string" ? x : x?.t)).join("|") }; }
console.log(el("ul", [1, 2].map(n => el("li", "i" + n))), el("p", el(1), el(2, "a")));
interface TreeNode { v: number; l: TreeNode | null; r: TreeNode | null }
const insert = (t: TreeNode | null, v: number): TreeNode => { if (!t) { const n = {} as TreeNode; n.v = v; n.l = null; n.r = null; return n; } if (v < t.v) t.l = insert(t.l, v); else t.r = insert(t.r, v); return t; };
let root: TreeNode | null = null; for (const v of [5, 2, 8, 1]) root = insert(root, v);
console.log(JSON.stringify(root), root!.l!.l!.v, root!.r!.l === null);
