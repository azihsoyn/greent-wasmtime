class T { r(f, n) { this.f = f; this.n = n; } } const t = new T(); let total = 1; t.r(function tick(e) { t.r(tick, 3); }, 1); t.f(1); console.log(t.n);
