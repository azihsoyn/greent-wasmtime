class R { t = {}; a(p) { this.t[p] = 1; } v() { return Object.keys(this.t); } f = () => this.v(); } const r = new R(); r.a("/"); console.log(r.f());
