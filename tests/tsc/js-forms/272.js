function mk() { const q = { f, get c() { return 1; } }; return q; function f() { } } const q = mk(); q.f = function (x) { return x * 2; }; console.log(q.f(4), q.c); q.g = 1;
