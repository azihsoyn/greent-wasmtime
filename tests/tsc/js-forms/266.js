function mk() { let n = 1; const q = { get c() { return n; }, set c(v) { n = v; } }; return q; } const q = mk(); q.d = function () { return q.c; }; q.c = 3; console.log(q.d(), q.c);
