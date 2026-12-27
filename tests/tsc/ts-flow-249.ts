// Variables that begin as null or empty, and functions without types.
{ let best; for (const x of [3, 5, 1]) if (best === undefined || x > best) best = x; console.log(best); }
{ let s = null; for (const w of ["a", "bb"]) if (s === null || w.length > s.length) s = w; console.log(s); }
{ const m = new Map(); m.set("a", 1); m.set("b", 2); for (const [k, v] of m) console.log(k, v + 1); }
{ const s = new Set(); for (const x of "hello") s.add(x); console.log(s.size, [...s].join("")); }
{ const o = {}; o["a"] = 1; for (const k of ["x", "y"]) o[k] = k.length; console.log(o); }
{ const cache = {}; const fib = (n: number): number => n < 2 ? n : (cache[n] ??= fib(n - 1) + fib(n - 2)); console.log(fib(30), Object.keys(cache).length); }
{ const counts = {}; for (const c of "banana") counts[c] = (counts[c] || 0) + 1; console.log(counts, Object.entries(counts).sort((a, b) => b[1] - a[1])[0]); }
{ const g = {}; for (const w of ["ab", "ac", "b"]) (g[w[0]] ??= []).push(w); console.log(g); }
{ const arr = new Array(3); arr[0] = "x"; console.log(arr.length, arr[0]); }
{ const arr = new Array(3).fill(0).map((_, i) => i * i); console.log(arr); const m2 = Array.from(Array(2), () => Array(2).fill("")); m2[0][1] = "q"; console.log(m2); }
{ const node = { v: 1, next: null }; const head = { v: 0, next: node }; console.log(head.next.v, node.next); }
{ let list = null; for (const v of [1, 2, 3]) list = { v, next: list }; let t = 0; for (let n = list; n; n = n.next) t += n.v; console.log(t); }
{ const state = { user: null as { name: string } | null, n: 0 }; state.user = { name: "a" }; console.log(state.user.name, state); }
{ const opts = { a: 1, ...(true && { b: 2 }), ...(false && { c: 3 }) }; console.log(opts); }
{ const f = (a, b = a + 1) => [a, b]; console.log(f(1), f(1, 5)); }
{ const [first, ...rest] = [1, 2, 3], { length } = "abc"; console.log(first, rest, length); }
{ let i; for (i = 0; i < 3; i++); console.log(i); let msg; try { msg = JSON.parse("{").a; } catch { msg = "bad"; } console.log(msg); }
{ const q = [[0, 0]]; const seen = new Set(["0,0"]); while (q.length) { const [x, y] = q.shift()!; for (const [dx, dy] of [[1, 0], [0, 1]]) { const k = `${x + dx},${y + dy}`; if (x + dx < 3 && y + dy < 3 && !seen.has(k)) { seen.add(k); q.push([x + dx, y + dy]); } } } console.log(seen.size); }
{ const memo = new Map(); const f = (n: number): bigint => { if (n < 2) return 1n; if (!memo.has(n)) memo.set(n, BigInt(n) * f(n - 1)); return memo.get(n); }; console.log(f(20)); }
{ const by = (xs, k) => xs.reduce((a, x) => { (a[x[k]] = a[x[k]] || []).push(x); return a; }, {}); console.log(by([{ t: "a", n: 1 }, { t: "b", n: 2 }, { t: "a", n: 3 }], "t")); }
{ const b = []; for (const w of ["a", "bb"]) (b[w.length] ??= []).push(w); console.log(b[1]); }
{ const b = []; const w = "bb"; (b[2] ??= []).push(w); console.log(b[2]); }
{ const g = {}; for (const [a, b] of [["x", "y"], ["x", "z"]]) { g[a] ??= {}; g[a][b] = 1; } console.log(g, g["x"]["y"]); }
{ const g = {}; for (const [a, b] of [["x", "y"], ["x", "z"]]) (g[a] ||= {})[b] = a + b; console.log(g); }
{ const o = {}; console.log(o, Object.keys(o).length, JSON.stringify(o)); }
{ const f = (xs: string[]) => { const o = {}; for (const x of xs) { if (x in o) o[x]++; else o[x] = 1; } return o; }; console.log(f(["a", "b", "a"])); }
{ const f = (xs: string[]) => { const o = {}; xs.forEach(x => { o[x] = (o[x] ?? 0) + 1; }); return o; }; const r = f(["a", "b", "a"]); for (const k in r) console.log(k, r[k]); }
{ const o = {}; for (const [k, v] of Object.entries({ a: 1, b: "x" })) o[k.toUpperCase()] = v; console.log(o, Object.entries(o).length); }
{ let cur = null; const out = []; for (const x of [1, 1, 2]) { if (!cur || cur.x !== x) { cur = { x, n: 0 }; out.push(cur); } cur.n++; } console.log(out); }
{ let m = null; const re = /(\d)/g; while ((m = re.exec("a1b2")) !== null) console.log(m[1], m.index); }
{ let root = null; const add = (v: number) => { root = { v, up: root }; }; add(1); add(2); console.log(root.v, root.up.v); }
{ let timer = null; const start = () => { if (timer !== null) return "running"; timer = setTimeout(() => { timer = null; }, 1); return "started"; }; console.log(start(), start()); }
{ let r = null; try { r = JSON.parse('{"a":1}'); } catch { } console.log(r.a, r); }
{ const add = (a, b) => a + b; console.log(add(1, 2), add("a", "b")); }
{ const by = (xs, k) => { const o = {}; for (const x of xs) (o[x[k]] ??= []).push(x); return o; }; console.log(by([{ t: "a", n: 1 }, { t: "b", n: 2 }, { t: "a", n: 3 }], "t")); }
{ const f = (cb) => cb(2); console.log(f(x => x * 2), f((n: number) => "n" + n)); }
{ const wrap = (f) => (...a) => { console.log("call", a.length); return f(...a); }; console.log(wrap((a: number, b: number) => a * b)(3, 4)); }
{ const { a, b = 2 } = { a: 1 } as any; const g = ({ x, y = 1 }) => x + y; console.log(a, b, g({ x: 2 })); }
{ const add = a => b => a + b; console.log(add(1)(2), add("x")("y")); }
{ const compose = (...fs) => (x) => fs.reduceRight((v, f) => f(v), x); console.log(compose(x => x + 1, x => x * 2)(5)); }
{ const fact = (n: number) => n <= 1 ? 1 : n * fact(n - 1); console.log(fact(5) + 1); }
{ const even = (n: number) => n === 0 ? true : odd(n - 1); const odd = (n: number) => n === 0 ? false : even(n - 1); console.log(even(10), odd(7)); }
{ const walk = (t: any) => { if (!t) return []; return [...walk(t.l), t.v, ...walk(t.r)]; }; console.log(walk({ v: 2, l: { v: 1 }, r: { v: 3 } })); }
{ const clone = (v) => Array.isArray(v) ? v.map(clone) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, clone(x)])) : v; console.log(clone({ a: [1, { b: 2 }], c: null })); }
export {};
