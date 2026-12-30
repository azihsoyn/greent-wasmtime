const T = BigInt(2), O = BigInt(1); function F() {} F.prototype = { d: O, str: function () { return this["d"] % T; } }; console.log(new F().str());
