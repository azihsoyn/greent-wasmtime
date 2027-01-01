exports.Mop = function Mop(a) { if (!(this instanceof Mop)) return new Mop(a); this.a = a; }; console.log(new exports.Mop(4), exports.Mop(3));
