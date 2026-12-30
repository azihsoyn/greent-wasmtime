function ext(q) { q.d = 7; q["e"] = 8; return q; } const q = ext({ p: 1, get c() { return this.p; } }); console.log(q.d, q.c, q.e, Object.keys(q));
