var J = (w) => { var K = Symbol("k"), n = 1; class A { [K](t) { return t + n; } } w.B = A; w.K = K; }; const w = {}; J(w); console.log(new w.B()[w.K](1));
