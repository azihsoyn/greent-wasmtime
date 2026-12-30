var I = module.exports = function (a1) { this.b = a1; }; I.MAX = 3; I.prototype = { constructor: I, val: function () { return this.b; } }; console.log(new I(5).val(), I.MAX);
