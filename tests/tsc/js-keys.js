function put(o, k, v) { o[k] = v; } const r = JSON.parse("{}"); put(r, 5, "a"); put(r, "x", 1); put(r, true, 2); put(r, null, 3); console.log(r, r[5], r["5"], r.x); delete r[5]; console.log(r); r[1.5] = 1; r[1.5]++; console.log(r);
const xs = [1, 2]; put(xs, 0, "z"); put(xs, "1", "y"); console.log(xs);
