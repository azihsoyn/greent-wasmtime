// Text that is not there: a part of `split`, a group of a match, `words[i]` past the end.
{ const f = (s: string) => { const [k, v] = s.split("="); return { k, v }; }; const r = f("a"); console.log(JSON.stringify(r), JSON.stringify([r.v]), r.v === undefined, r.v == null, r.v === null, typeof r.v, `${r.v}`, r.v + "!"); }
{ const f = (s: string) => { const [k, v] = s.split("="); return { k, v }; }; const r = f("a"); console.log(r.v ? "yes" : "no", r.v ?? "none", r.v || "empty", r.v?.length, !r.v); }
{ const w = ["a"]; const g = (s: string) => s === "a" ? 1 : s === undefined ? 2 : 3; console.log(g(w[0]), g(w[1]), g("z")); }
{ const w = ["a"]; const m = new Map<string, number>(); m.set(w[0], 1); m.set(w[3], 2); console.log(m.get(w[4]), m.size, [...m.keys()]); }
{ const w = ["b", "a"]; const x = w[7]; const s = new Set([x, "a"]); console.log(s.has(w[9]), s, [x, x].length, [x].includes(x)); }
{ const w = ["b", "a"]; const x = w[7]; console.log([x, "q"].join("-"), String(x), x === w[8], x === w[0], [x, "b"].indexOf("b")); }
{ const w = ["b", "a"]; const u: unknown = w[5]; console.log(u, u === undefined, typeof u); const v: string | undefined = w[6]; console.log(v, v === undefined); const n: string | null = w[6]; console.log(n); }
{ const w = ["b", "a"]; const u: any = w[5]; console.log(u, u === undefined); const o: Record<string, string> = { a: w[5] }; console.log(o, o.a, Object.values(o), "a" in o); }
{ const w = ["b", "a"]; const f = (x: string = "dflt") => x; console.log(f(w[0]), f(w[5])); }
{ const w = ["b", "a"]; class C { constructor(public_: string) { this.p = public_; } p: string; } const c = new C(w[9]); console.log(c, c.p, JSON.stringify(c)); }
{ const w = ["b", "a"]; switch (w[4]) { case "b": console.log(1); break; case undefined: console.log(2); break; default: console.log(3); } }
{ const w = ["b", "a"]; const t = w.map((x, i) => w[i + 1]); console.log(t, t.filter(Boolean), t.length); console.log(w.map((x, i) => x + w[i + 1])); }
{ const w = ["b", "a"]; const parse = (s: string) => { if (!s) return "none"; return s.trim(); }; console.log(parse(w[0]), parse(w[2])); }
{ const w = ["b", "a"]; const o = { ...{ x: w[3], y: "k" } }; console.log(o, Object.entries(o), structuredClone(o)); }
