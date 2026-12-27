var _ = function () { function M(t) { this.x = t; } var m = M.prototype; return m.get = function () { return this.x; }, m.twice = function () { return this.get() * 2; }, M; }();
console.log(new _(4).twice());
