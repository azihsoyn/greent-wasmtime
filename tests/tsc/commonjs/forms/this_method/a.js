module.exports = { n: 1, a() { return this.n; }, b: function () { return this.a() + 1; } };
