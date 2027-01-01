const E = function F(m) { this.m = m; }; E.prototype.k = function () { return this.m; }; console.log(new E("b"), E.name, E);
