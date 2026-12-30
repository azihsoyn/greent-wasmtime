const mk = () => ({ p: 1, get c() { return this.p; } }); const q = mk(); q.d = 7; console.log(q.d, q.c, "d" in q);
