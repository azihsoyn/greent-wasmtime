module.exports = function Foo(a) { this.a = a; }; module.exports.prototype.x = function () {}; console.log(new module.exports(1));
