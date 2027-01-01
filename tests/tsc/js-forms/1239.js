var J = (w) => { var K = Symbol("k"); class A { [K](t) { return t + 1; } } w.B = A; w.K = K; }; const w = {}; J(w); console.log(new w.B()[w.K](1));
