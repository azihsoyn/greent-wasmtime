const src = { a: 1, b: "x", c: true };
const q = Object.fromEntries((["a", "c"] as const).map((k) => [k, src[k]])) as { a: number; c: boolean }; console.log(q.a, q.c, q);
