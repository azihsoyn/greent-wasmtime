var util = require("util"); var E = require("events"); function D(x) { this.b = x; } util.inherits(D, E); D.prototype.g = function () { return this.b; }; const d = new D(5); console.log(d.g());
