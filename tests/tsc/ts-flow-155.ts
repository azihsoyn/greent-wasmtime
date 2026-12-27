{ const s = null as unknown as string; console.log(s === null, s == null, s ?? "x", s ? 1 : 2, s); }
{ const f = (s: string) => { if (s === null) return "null"; if (!s) return "empty"; return s; }; console.log(f(null as any as string), f(""), f("a")); }
{ const need = (o: { name: string }) => { if (o.name == null) throw new TypeError("name is null"); return o.name; }; try { need({ name: null as unknown as string }); } catch (e) { console.log((e as Error).message); } console.log(need({ name: "n" })); }
