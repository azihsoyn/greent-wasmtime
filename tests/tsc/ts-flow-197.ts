// Sets, maps and class instances made of an `any`.
{ const v: any = [1, 2, 2]; const s = new Set(v); console.log(s, s.size); }
{ const v: any = [["a", 1]]; const s = new Map(v); console.log(s, s.get("a")); }
{ const f = (x: any) => new Set(x.set); console.log(f({ set: ["q"] }).has("q")); const s: Set<string> = new Set(JSON.parse('["a"]')); console.log(s); }
{ const f = (a: ArrayLike<number>) => { let s = 0; for (let i = 0; i < a.length; i++) s += a[i]; return s + Array.from(a).length; }; console.log(f([1, 2])); }
{ const f = <T,>(a: ArrayLike<T>) => a[0]; console.log(f(["x"]), f([1])); }
{ const s = JSON.stringify({ a: new Set(["q"]) }, (_, v) => v instanceof Set ? { set: [...v] } : v); console.log(s); const o = JSON.parse(s, (_, v) => v && typeof v === "object" && Array.isArray(v.set) ? new Set(v.set) : v) as { a: Set<string> }; console.log(o.a.has("q"), o.a.size); }
{ const v: any = { set: ["q"] }; const x: any = new Set(v.set); const y = x as Set<string>; y.add("z"); console.log(y.has("q"), y); }
{ const s = JSON.stringify([...new Map([["a", [1, 2]], ["b", []]])]); const v: any = JSON.parse(s); const m = new Map(v) as Map<string, number[]>; console.log(m.get("a")!.length, m); const u: unknown = new Map(v); const k = u as Map<string, number[]>; console.log(k.get("a")![1] + 1); }
{ class P { x = 0; tags: string[] = []; name?: string; #s = 1; sum() { return this.x + this.tags.length + this.#s; } } const p = Object.assign(new P(), JSON.parse('{"x":4,"tags":["a","b"]}')); console.log(p.sum(), p, p.tags.includes("a")); }
{ class P { x = 0; at: { a: number }[] = []; static from(s: string): P { return Object.assign(new P(), JSON.parse(s)); } } const p = P.from('{"at":[{"a":2}]}'); console.log(p.at[0].a, p.x, P.from("null").at.length); }
{ class P { x = 0; m = new Map<string, number>(); } const v: any = { x: 2, m: new Map([["k", 3]]) }; const p = Object.assign(new P(), v) as P; console.log(p.m.get("k"), p.x); }
