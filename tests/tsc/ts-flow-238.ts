// `{} as T`: objects whose fields come later.
{ type U = { id: number; name: string }; const u = {} as U; u.id = 1; u.name = "a"; console.log(u); }
{ type U = { id: number; name: string; tags: string[] }; const u = {} as U; console.log(u.id, u.name, u.tags, Object.keys(u)); u.name = "x"; console.log(u, JSON.stringify(u), "id" in u); }
{ type U = { id: number; ok: boolean; d: Date }; const make = (): U => { const u = {} as U; u.id = 4; u.d = new Date(0); u.ok = false; return u; }; console.log(make()); }
{ type U = { id: number; name: string }; const us: U[] = []; for (let i = 0; i < 2; i++) { const u = {} as U; u.name = "u" + i; u.id = i; us.push(u); } console.log(us); }
{ type U = { id: number; name: string }; let u: U = {} as U; u = { ...u, id: 3 }; console.log(u.id, u.name); u.name = "q"; console.log(u.name.length); }
{ type U = { id: number; name: string }; const u = {} as any as U; u.id = 3; console.log(u.id); }
{ type U = { id: number; name: string }; const u = { id: 1 } as U; console.log(u.id, u.name, u); }
{ type U = { id: number; ok: boolean; name: string; tags: string[] }; const u = {} as U; console.log(u.id === undefined, u.ok === undefined, u.name === undefined, u.tags === undefined, typeof u.id, typeof u.ok, typeof u.name, typeof u.tags); console.log(u.id ?? 7, u.ok ?? "none", u.name ?? "n", u.tags?.length, u.ok ? 1 : 2, !u.ok, u.id + 1); }
{ type U = { n: number; list: string[]; by: Map<string, number> }; const u = {} as U; u.list ??= []; u.list.push("a"); u.by ??= new Map(); u.by.set("x", 1); u.n ??= 3; u.n += 1; console.log(u); u.list ??= ["no"]; console.log(u.list); }
{ type U = { a: number; b: boolean; c: string }; const u = {} as U; console.log(Object.keys(u), Object.values(u), Object.entries(u), { ...u }, JSON.stringify([u]), structuredClone(u)); u.b = false; console.log(Object.keys(u), Object.values(u), { ...u, c: "z" }, JSON.stringify(u), structuredClone(u), Object.assign({}, u)); for (const k in u) console.log(k); }
{ type U = { a: number; b: string }; const f = (u: U) => `${u.a}-${u.b}`; console.log(f({} as U), f({ a: 1, b: "x" })); const us = [{} as U, { a: 2, b: "y" }]; console.log(us, us.map(u => u.b), us.filter(u => u.a !== undefined).length); }
{ type Handlers = { open: () => string; close: (n: number) => number }; const h = {} as Handlers; h.open = () => "o"; console.log(h.open(), typeof h.close, h.close === undefined); h.close = n => n + 1; console.log(h.close(1)); }
{ type P = { x: number; y: number }; type L = { from: P; to: P }; const l = { from: {} } as L; l.from.x = 1; console.log(l, l.to === undefined); }
{ type U = { a: number; b: string }; let u = {} as U; const save = u; u.a = 1; console.log(save === u, save.a, "b" in u, Object.hasOwn(u, "a"), u.hasOwnProperty("b")); }
{ type U = { a: number; b: string }; const u = {} as Partial<U> as U; u.a = 1; console.log(u); const w = {} as unknown as U; w.b = "k"; console.log(w); }
