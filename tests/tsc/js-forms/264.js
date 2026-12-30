function mk() { const q = { p, get c() { return 1; } }; return q; function p() { return q.c; } } const q = mk(); q.d = 7; console.log(q.d, q.p());
