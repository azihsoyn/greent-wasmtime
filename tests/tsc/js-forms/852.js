const zp = {}; function I(d) { this.def = d; } I.prototype = zp; zp.hi = function () { return this.def; }; console.log(new I(4).hi());
