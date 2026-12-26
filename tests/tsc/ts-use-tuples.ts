// Tuples whose last elements can be left out.
type T = [a: string, b?: number]; const t: T = ["a"], u: T = ["b", 2];
{ console.log(t, u, JSON.stringify(t), JSON.stringify(u)); }
{ console.log([...t].length, [...u]); }
{ for (const x of t) console.log(x); }
{ const [a, b = 5] = t; console.log(a, b); }
{ console.log(t.map((x) => typeof x), u.map((x) => typeof x)); }
{ const g = (...xs: T) => xs.length; console.log(g("x"), g("x", 1)); }
{ console.log(t.join("-"), u.join("-"), t.slice(0), t.includes("a")); }
{ console.log(Object.keys(t), 1 in t, 1 in u); const w: [string, number | undefined] = ["a", undefined]; console.log(w, w.length, JSON.stringify(w)); }
{ const f = (x: string, y?: number) => `${x}${y}`; console.log(f(...t), f(...u)); }
{ t[1] = 4; console.log(t.length, t); if (t[1] !== undefined) console.log(t[1] + 1); type R = [number, ("a" | "b")?, boolean?]; const r: R[] = [[1], [2, "a"], [3, "b", true], [4, undefined, false]]; for (const x of r) console.log(x.length, x); }
{ console.log(Array.isArray(t), t.length === 1 ? "one" : "two", u.length === 2 ? u[1] : 0); }
