class R { t = {}; a(p) { this.t[p] = 1; } then = () => 5; } const r = new R(); r.a("/"); console.log(r.t);
