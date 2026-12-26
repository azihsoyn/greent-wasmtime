function pick(C, a) { return new C(a[0]); } function D(v) { this.v = v; } D.max = function () { return pick(this, arguments); }; console.log(D.max(1, 5, 3).v);
