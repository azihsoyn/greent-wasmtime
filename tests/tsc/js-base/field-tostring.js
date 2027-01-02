class R { t = {}; u = { k: 1 }; a(p) { this.t[p] = 1; this.u[p] = 2; } toString() { return "5"; } } const r = new R(); r.a("/"); console.log(r.t, r.u);
