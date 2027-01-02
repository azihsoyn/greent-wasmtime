class R { t = {}; a(p) { this.t[p] = 1; } toJSON = () => 5; } const r = new R(); r.a("/"); console.log(JSON.stringify(r));
