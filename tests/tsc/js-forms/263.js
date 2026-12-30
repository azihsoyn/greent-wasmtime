function mk() { const q = { get c() { return 1; } }; return q; } const q = mk(); q.d = 7; console.log(q.d, q.c);
