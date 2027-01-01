function mk(f) { class N { constructor() { this.v = 7; } get m() { return f; } } return new N(); } console.log(mk(function (a) { return this.v + a; }).m(1), mk("x").m);
