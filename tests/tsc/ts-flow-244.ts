// Arrays that begin empty and have no types.
{ const o = []; o.push("a"); console.log(o); }
{ const f = (xs: string[]) => { const o = []; xs.forEach(x => o.push(x)); return o; }; console.log(f(["a", "b"]).join("+")); }
{ const f = (xs: string[]) => { const o = []; xs.forEach((x, i) => { if (i % 2) o.push([x, i]); }); return o; }; console.log(f(["a", "b"])); }
{ const f = (n: number) => { let o = []; for (let i = 0; i < n; i++) { const row = []; for (let j = 0; j < i; j++) row.push(`${i}${j}`); o.push(row); } o = o.filter(r => r.length); return o; }; console.log(f(3), f(3).flat().length); }
{ const q = []; q.push({ id: 1, name: "a" }); q.push({ id: 2, name: "b" }); console.log(q.map(x => x.name), q.find(x => x.id === 2)?.name, q.length); }
{ const st = []; for (const ch of "a(b)c") { if (ch === "(") st.push(ch); else if (ch === ")") console.log(st.pop()); } console.log(st.length); }
{ const f = (n: number) => { const o = []; o.push(n); if (n > 1) o.push(...f2(n - 1)); return o; }; const f2 = (n: number): number[] => n > 0 ? [n] : []; console.log(f(3)); }
{ const t = []; t.push(new Date(0)); t.push(new Map([["a", 1]])); console.log(t.length, t[0] instanceof Date); }
{ const ps = []; for (let i = 0; i < 3; i++) ps.push(Promise.resolve(i * 2)); console.log(await Promise.all(ps)); }
{ const hs = []; hs.push(() => 1); hs.push(() => 2); console.log(hs.map(h => h())); }
{ const parts = []; const n = 5; if (n > 3) parts.push("big"); parts.push(n % 2 ? "odd" : "even"); const s: string = parts.join(" "); console.log(s, parts.includes("odd"), [...parts, "x"]); }
{ const a = []; a[0] = "x"; a[2] = "z"; console.log(a.length, a[0]); }
{ const o = []; o.push(null); o.push("a"); console.log(o, o.filter(x => x !== null)); }
{ const e = []; console.log(e.length, e, JSON.stringify(e)); const r = []; r.unshift("b"); r.unshift("a"); r.splice(1, 0, "m"); console.log(r, r.reverse()); }
{ console.log(await Array.fromAsync([Promise.resolve(1), 2, Promise.resolve(3)])); console.log(await Array.fromAsync(new Set(["a", "b"]), s => s.toUpperCase())); }
{ const rows = "a,1\nb,2".split("\n"); const out = []; for (const r of rows) { const [k, v] = r.split(","); out.push({ k, v: Number(v) }); } out.sort((a, b) => b.v - a.v); console.log(out, out[0].k); }
{ const lines = []; let cur = []; for (const w of "the quick brown fox jumps".split(" ")) { if (cur.join(" ").length + w.length > 9) { lines.push(cur.join(" ")); cur = []; } cur.push(w); } if (cur.length) lines.push(cur.join(" ")); console.log(lines); }
{ const grid = []; for (let y = 0; y < 2; y++) { grid.push([]); for (let x = 0; x < 2; x++) grid[y].push(x * y); } console.log(grid); }
{ const grid = []; for (let y = 0; y < 2; y++) { grid[y] = []; for (let x = 0; x < 2; x++) grid[y][x] = `${x}${y}`; } console.log(grid); }
{ const errs = []; for (const s of ["1", "{", "x"]) try { JSON.parse(s); } catch (e) { errs.push(e); } console.log(errs.length, errs[0] instanceof SyntaxError); }
{ const evens = [], odds = []; for (let i = 0; i < 5; i++) (i % 2 ? odds : evens).push(i); console.log(evens, odds); }
{ const a = [], b = []; for (const s of ["x", "yy"]) (s.length > 1 ? b : a).push(s); console.log(a, b); }
{ const res: unknown[] = []; const seen = []; for (const x of [1, "a", null]) { if (seen.includes(x)) continue; seen.push(x); res.push(x); } console.log(seen, res); }
{ const g = []; for (let i = 0; i < 2; i++) { g.push([]); for (let j = 0; j < 2; j++) { g[i].push([]); g[i][j].push("k" + i + j); } } console.log(JSON.stringify(g)); }
{ const g = []; g.push([]); g.push([]); console.log(g, g.length); }
{ const b = []; for (const w of ["a", "bb", "cc"]) (b[w.length] ??= []).push(w); console.log(b[1], b[2].length); }
{ const heap = []; const push = (v: { p: number; s: string }) => { heap.push(v); heap.sort((a, b) => a.p - b.p); }; push({ p: 2, s: "b" }); push({ p: 1, s: "a" }); while (heap.length) console.log(heap.shift()!.s); }
{ const xs = []; let i = 0; while (i < 3) xs[i++] = i % 2 === 0; console.log(xs, xs.some(x => x), xs.every(Boolean)); }
{ const ids = []; const users = [{ id: "u1", tags: ["x"] }, { id: "u2", tags: [] }]; for (const { id, tags } of users) { ids.push(id); ids.push(...tags); } console.log(ids, new Set(ids).size); }
{ const ts = []; const m = "12"; ts.push(m > "1" ? { t: "num", v: Number(m) } : { t: "op", v: m }); console.log(ts); }
{ const ts: ({ t: string; v: number } | { t: string; v: string })[] = []; const m = "12"; ts.push(m > "1" ? { t: "num", v: Number(m) } : { t: "op", v: m }); console.log(ts); }
{ const b = []; const w = "x"; (b[0] ??= []).push(w); console.log(b[0]); }
{ const users = [{ id: "u1", tags: ["x"] }, { id: "u2", tags: [] }]; const t = users[1].tags; console.log(users.flatMap(u => u.tags).join(), t.length); }
{ const users = [{ id: "u1", tags: [] }, { id: "u2", tags: ["x", "y"] }]; for (const { tags } of users) for (const t of tags) console.log(t.toUpperCase()); }
{ const f = (b: boolean) => ({ xs: b ? ["a"] : [], n: 1 }); console.log(f(true).xs.map(x => x + 1), f(false)); }
{ const us = [{ id: 1, tags: [] }, { id: 2, tags: ["x"] }]; console.log(us, us[1].tags[0].length); }
{ const us = [{ id: 2, tags: ["x"] }, { id: 1, tags: [] }]; const ids = []; for (const u of us) ids.push(...u.tags); console.log(ids, us); }
{ const g = { a: [], b: ["c"], c: [] } as Record<string, string[]>; console.log(g.a.length, g); }
{ const t = [[], ["a"], []]; console.log(t.map(x => x.length), t.flat()); }
{ const cs = [{ n: "a", kids: [{ n: "b", kids: [] }] }, { n: "c", kids: [] }]; console.log(JSON.stringify(cs), cs[0].kids[0].n); }
{ const s = { todo: [], done: ["x"] }; console.log(s.todo.length, s); }
{ const xs = [{ a: [] }, { a: [] }]; console.log(xs); }
{ const xs = [{ a: [], b: 1 }, { a: [1], b: 2 }, { a: [2, 3], b: 3 }]; console.log(xs.reduce((n, x) => n + x.a.length, 0), xs); }
export {};
