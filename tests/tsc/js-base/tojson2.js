function A() {} A.prototype.toJSON = function (k) { return k + "!"; }; console.log(JSON.stringify({ q: new A() }), JSON.stringify(new A()));
