const O = 1; function F(a) { this.s = a; } F.prototype = { s: O, g: function () { return this.s; } }; function mk() { const f = Object.create(F.prototype); f.s = 3; return f; } console.log(mk().s);
