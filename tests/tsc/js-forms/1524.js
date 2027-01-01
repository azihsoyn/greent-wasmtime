const E = function Error(m) { this.m = m; }; E.prototype.k = function () { return this.m; }; console.log(new E("a").k(), new E("b"), new Error("c").message);
