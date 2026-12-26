const o = Object.fromEntries([["a", 1], ["c", 2]]) as { a: number; c: number }; console.log(o.a + o.c, o);
const p = Object.fromEntries(["a", "c"].map((k) => [k, k + "!"])) as { a: string; c: string }; console.log(p.a, p);
