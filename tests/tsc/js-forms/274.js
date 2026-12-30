const q = { p: 1, f(x) { return x; }, get c() { return this.p; } }; q.f = (...a) => a.length; console.log(q.f(4, 5, 6), q.c); q.f = "text"; console.log(q.f, q);
