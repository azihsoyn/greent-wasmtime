function mk(name) { const zp = { hi() { return this.def; } }; function I(d) { this.def = d; } I.prototype = zp; return I; } const C = mk("a"); console.log(new C(3).hi());
