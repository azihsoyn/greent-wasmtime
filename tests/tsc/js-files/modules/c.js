function C(re) { if (!(this instanceof C)) return new C(re); this.re = re; }
C.prototype = { re: 0, abs: function () { return this.re; }, toString: function () { return "c" + this.re; } };
C.ZERO = new C(0);
export { C as default, C };
