module.exports = (function () { "use strict"; var k = 3; var _ = function () { function M(t) { this.x = t + k; } var m = M.prototype; return m.get = function () { return this.x; }, M; }(); var O = function (t) { return new _(t); }; O.z = k; return O; })();
console.log(module.exports(2).get());
