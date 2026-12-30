class T { r(f, n) { this.f = f; this.n = n; } } const t = new T(); t.q = t.r; let total = 1; t.r = function (cb) { t.q(function tick(e) { t.q(tick, 3); }, 1); }; t.r(); t.f(1); console.log(t.n);
