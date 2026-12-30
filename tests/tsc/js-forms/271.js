const q = { p: 1, f(x) { this.p += x; }, get c() { return this.p; } }; q.f(1); q.f = (x) => x * 2; console.log(q.f(4), q.c);
