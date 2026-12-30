var I = exports.I = function (a1) { this.b = a1; }; I.prototype = { val: function () { return this.b; } }; console.log(new I(5).val());
