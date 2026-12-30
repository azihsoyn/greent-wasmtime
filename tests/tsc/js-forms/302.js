const o = { r(f, n) { this.f = f; this.n = n; } }; o.r(function tick(e) { o.r(tick, 3); }, 1); o.f(1); console.log(o.n);
