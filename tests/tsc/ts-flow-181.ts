// A small type checker for a lambda calculus with let-polymorphism.
type Type = { tag: "var"; id: number; ref: Type | null } | { tag: "con"; name: string; args: Type[] };
type Scheme = { vars: number[]; type: Type };
type Term =
  | { t: "lit"; value: number | boolean | string }
  | { t: "id"; name: string }
  | { t: "lam"; param: string; body: Term }
  | { t: "app"; fn: Term; arg: Term }
  | { t: "let"; name: string; value: Term; body: Term }
  | { t: "if"; c: Term; a: Term; b: Term };
let next = 0;
const fresh = (): Type => ({ tag: "var", id: next++, ref: null });
const con = (name: string, ...args: Type[]): Type => ({ tag: "con", name, args });
const fn = (a: Type, b: Type) => con("->", a, b);
const [INT, BOOL, STR] = ["int", "bool", "string"].map((n) => con(n));
function prune(t: Type): Type { if (t.tag === "var" && t.ref) return (t.ref = prune(t.ref)); return t; }
function occurs(v: number, t: Type): boolean { t = prune(t); return t.tag === "var" ? t.id === v : t.args.some((a) => occurs(v, a)); }
function show(t: Type, names = new Map<number, string>()): string {
  t = prune(t);
  if (t.tag === "var") { if (!names.has(t.id)) names.set(t.id, String.fromCharCode(97 + names.size)); return "'" + names.get(t.id); }
  if (t.name === "->") { const [a, b] = t.args; const l = show(a, names); return `${prune(a).tag === "con" && (prune(a) as Extract<Type, { tag: "con" }>).name === "->" ? `(${l})` : l} -> ${show(b, names)}`; }
  return t.args.length ? `${t.name}<${t.args.map((a) => show(a, names)).join(", ")}>` : t.name;
}
class TypeError_ extends Error { readonly a: Type; readonly b: Type; constructor(a: Type, b: Type) { super(`cannot unify ${show(a)} with ${show(b)}`); this.a = a; this.b = b; this.name = "TypeError_"; } }
function unify(a: Type, b: Type): void {
  a = prune(a); b = prune(b);
  if (a === b) return;
  if (a.tag === "var") { if (occurs(a.id, b)) throw new Error("infinite type"); a.ref = b; return; }
  if (b.tag === "var") return unify(b, a);
  if (a.name !== b.name || a.args.length !== b.args.length) throw new TypeError_(a, b);
  a.args.forEach((x, i) => unify(x, (b as typeof a).args[i]));
}
type Env = ReadonlyMap<string, Scheme>;
function free(t: Type, out = new Set<number>()): Set<number> { t = prune(t); if (t.tag === "var") out.add(t.id); else for (const a of t.args) free(a, out); return out; }
function generalize(env: Env, type: Type): Scheme {
  const bound = new Set([...env.values()].flatMap((s) => [...free(s.type)].filter((v) => !s.vars.includes(v))));
  return { vars: [...free(type)].filter((v) => !bound.has(v)), type };
}
function instantiate({ vars, type }: Scheme): Type {
  const m = new Map(vars.map((v) => [v, fresh()]));
  const go = (t: Type): Type => { t = prune(t); return t.tag === "var" ? m.get(t.id) ?? t : { ...t, args: t.args.map(go) }; };
  return go(type);
}
function infer(env: Env, e: Term): Type {
  switch (e.t) {
    case "lit": return typeof e.value === "number" ? INT : typeof e.value === "boolean" ? BOOL : STR;
    case "id": { const s = env.get(e.name); if (!s) throw new ReferenceError(`unbound ${e.name}`); return instantiate(s); }
    case "lam": { const p = fresh(); return fn(p, infer(new Map([...env, [e.param, { vars: [], type: p }]]), e.body)); }
    case "app": { const r = fresh(); unify(infer(env, e.fn), fn(infer(env, e.arg), r)); return r; }
    case "let": return infer(new Map(env).set(e.name, generalize(env, infer(env, e.value))), e.body);
    case "if": { unify(infer(env, e.c), BOOL); const a = infer(env, e.a); unify(a, infer(env, e.b)); return a; }
    default: { const never: never = e; return never; }
  }
}
const v = (name: string): Term => ({ t: "id", name }), lam = (param: string, body: Term): Term => ({ t: "lam", param, body });
const app = (f: Term, ...xs: Term[]) => xs.reduce<Term>((fn, arg) => ({ t: "app", fn, arg }), f), lit = (value: number | boolean | string): Term => ({ t: "lit", value });
const a = fresh();
const base: Env = new Map<string, Scheme>([["add", { vars: [], type: fn(INT, fn(INT, INT)) }], ["list", { vars: [(a as { id: number }).id], type: fn(a, con("list", a)) }]]);
const programs: Record<string, Term> = {
  id: lam("x", v("x")), k: lam("x", lam("y", v("x"))), s: lam("f", lam("g", lam("x", app(v("f"), v("x"), app(v("g"), v("x")))))),
  poly: { t: "let", name: "i", value: lam("x", v("x")), body: { t: "if", c: app(v("i"), lit(true)), a: app(v("i"), lit(1)), b: lit(2) } },
  inc: app(v("add"), lit(1)), lists: app(v("list"), app(v("list"), lit("a"))), omega: lam("x", app(v("x"), v("x"))), bad: app(v("add"), lit("a")), unbound: v("zz"), apply: lam("f", lam("x", app(v("f"), v("x")))),
};
for (const [n, p] of Object.entries(programs)) { try { console.log(n.padEnd(8), show(infer(base, p))); } catch (e) { if (e instanceof Error) console.log(n.padEnd(8), `${e.name}: ${e.message}`); } }
