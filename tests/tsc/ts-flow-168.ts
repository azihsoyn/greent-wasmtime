// Strings that are null, as JavaScript allows and the types do not say.
{ const s = null as unknown as string; console.log(s === null, s == null, s ?? "x", s ? 1 : 2, s); }
{ const f = (s: string) => { if (s === null) return "null"; if (!s) return "empty"; return s; }; console.log(f(null as any as string), f(""), f("a")); }
{ const need = (o: { name: string }) => { if (o.name == null) throw new TypeError("name is null"); return o.name; }; try { need({ name: null as unknown as string }); } catch (e) { console.log((e as Error).message); } console.log(need({ name: "n" })); }
{ const s = null as unknown as string; console.log({ s }, [s], JSON.stringify({ s })); }
{ const s = null as unknown as string; console.log(`${s}`, "a" + s, s + "b", String(s)); }
{ const s = null as unknown as string; const o = { s, n: 1 }; console.log(JSON.stringify(o), JSON.stringify([s, "a"]), JSON.stringify({ m: { s } }, null, 1)); }
{ const s = null as unknown as string; console.log(JSON.stringify(s)); class U { name!: string; constructor(n: string | null) { this.name = n as string; } } console.log(JSON.stringify(new U(s)), new U(s)); }
{ const f = (x: string | null) => { const s = x as string; return [s === null, typeof s]; }; console.log(f("a"), f(null)); }
{ const f = (x: string | null) => { const s = x as string; return [s?.length, s?.toUpperCase(), s?.trim().length ?? -1]; }; console.log(f("a"), f(null)); }
{ const v = null as unknown as string; switch (v) { case "a": console.log("a"); break; case "bc": console.log("a"); break; default: console.log("other"); } }
{ const v = null as unknown as string; console.log(v === "a", "a" === v, v !== "bc", v == null, ["a"].includes(v), [v].indexOf("a")); }
{ const v = null as unknown as string; console.log(typeof v, typeof v === "string", typeof v === "object"); }
{ const o: Record<string, string | null> = { a: null }; const v = o.a as string; if (!v) console.log("none", v ?? "d", v || "e"); }
