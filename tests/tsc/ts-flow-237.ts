// Reads past the end, and numbers from there in arithmetic.
{ const m = new Map([["a", 1]]); const f = (p: string) => { const [, name] = /^(\w+)/.exec(p) ?? []; return m.get(name) ?? "none"; }; console.log(f("a"), f("?")); }
{ const f = (p: string) => { const [, name, rest] = p.match(/^(\w+)(?::(.*))?$/) || []; return [name, rest]; }; console.log(f("a:b"), f("a"), f("?")); }
{ const f = (p: string) => { const m = /^(\w+)(?::(.*))?$/.exec(p); if (!m) return null; const [, name, rest] = m; return { name, rest }; }; console.log(f("a:b"), f("a"), f("?")); }
{ const [a, b] = "x".split("="); console.log(a, b); }
{ const f = (s: string) => { const [k, v] = s.split("="); return { k, v }; }; console.log(f("a=1"), f("a")); }
{ const f = (s: string) => { const parts = s.split("/"); return parts[2]; }; console.log(f("a/b/c"), f("a")); }
{ const xs = ["a"]; const i = xs.indexOf("z"); const x = xs[i]; console.log(x, x === undefined); }
{ type T = { n: number }; const ts: T[] = []; const t = ts[0]; console.log(t); if (t) console.log(t.n); else console.log("empty"); }
{ const f = (xs: number[]) => { const [a, b, c] = xs; return a + (b ?? 10) + (c ?? 100); }; console.log(f([1, 2, 3]), f([1])); }
{ const f = (xs: number[]) => xs[5] + 1; console.log(f([1])); }
{ const f = (xs: string[], i: number) => `<${xs[i]}>`; console.log(f(["a"], 0), f(["a"], 3)); }
{ const xs = [3, 1]; let max = xs[0]; for (let i = 0; i <= xs.length; i++) if (xs[i] > max) max = xs[i]; console.log(max); }
{ const g: number[][] = [[1, 2], [3, 4]]; const at = (y: number, x: number) => g[y]?.[x]; console.log(at(0, 1), at(5, 5), at(0, 9)); }
{ const q = [1, 2]; let x; while ((x = q.shift()) !== undefined) console.log(x); const y = q.pop(); console.log(y); }
{ const f = (xs: number[]) => xs[5] + 1; console.log(f([1]), f([1, 2, 3, 4, 5, 6])); }
{ const xs = [3, 1]; let max = xs[0]; for (let i = 0; i <= xs.length; i++) if (xs[i] > max) max = xs[i]; console.log(max); }
{ const f = (xs: number[], i: number) => [xs[i] * 2, 2 - xs[i], xs[i] / xs[i + 1], xs[i] % 2, 1 + xs[i], xs[i] < 1, xs[i] >= 1, 1 > xs[i]]; console.log(f([4, 2], 0), f([4, 2], 1), f([4, 2], 7), f([4, 2], -1), f([4, 2], 0.5)); }
{ const f = (xs: number[], i: number) => { let s = 0; s += xs[i]; s -= xs[i]; return s; }; console.log(f([1], 0), f([1], 1)); }
{ const f = (xs: number[], i: number) => xs[i] + "a"; console.log(f([1], 0)); const g = (xs: number[], i: number) => "a" + xs[i]; console.log(g([1], 0), g([1], 3)); }
{ const f = (xs: number[]) => { let n = 0; for (let i = 1; i <= xs.length; i++) n += xs[i] - xs[i - 1]; return n; }; console.log(f([1, 4]), f([1, 4, 9])); const d = [0, 1, 1, 2]; let up = 0; for (let i = 0; i < d.length; i++) if (d[i + 1] > d[i]) up++; console.log(up); }
{ const g = [[1, 2], [3, 4]]; const near = (y: number, x: number) => { let n = 0; for (let dx = -1; dx <= 1; dx++) if (g[y][x + dx] > 1) n++; return n; }; console.log(near(0, 0), near(1, 1)); }
{ const w = ["a", "b"]; const f = (i: number) => w[i] + "!" + w[i + 1]; console.log(f(0), f(1), f(2)); let s = ""; for (let i = 0; i <= w.length; i++) s += w[i]; console.log(s, s.length); }
