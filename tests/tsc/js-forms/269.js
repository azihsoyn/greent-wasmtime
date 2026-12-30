function ext(q) { const k = "z"; q[k] = 7; return q; } const q = ext({ p: 1, get c() { return this.p; } }); console.log(q.z, q.c, Object.keys(q));
