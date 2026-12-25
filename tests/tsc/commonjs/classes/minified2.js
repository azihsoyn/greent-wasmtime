var g = "en", D = {};
D[g] = 1;
var S = function (t) { return t instanceof _ }, _ = function () { function M(t) { this.$L = g; } var m = M.prototype; return m.s = function () { return S(this); }, M; }();
console.log(new _(4).s());
