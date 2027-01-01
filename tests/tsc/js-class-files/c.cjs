const T = (t, n = 3) => class { constructor(m) { this.m = m; this.t = t; } static make(m) { return new this(m); } get n() { return n; } };
module.exports = { T, one: 1 };
