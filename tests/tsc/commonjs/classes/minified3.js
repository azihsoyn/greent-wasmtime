var _ = function () { function M(t) { this.x = t; } var m = M.prototype; return m.clone = function () { return new _(this.x + 1); }, m.get = function () { return this.x; }, M; }();
console.log(new _(4).clone().get());
