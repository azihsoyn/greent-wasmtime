class R { constructor() { this.t = {}; } a(p) { this.t[p] = 1; } toJSON() { return 5; } } const r = new R(); r.a("/"); console.log(r.t);
