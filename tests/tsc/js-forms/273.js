const q = { p: 1, f(x) { this.p += x; }, get c() { return this.p; } }; q.f(1); q.f = function (x, y, z) { this.p += z; return [x, y, z]; }; console.log(q.f(4, 5, 6), q.c);
