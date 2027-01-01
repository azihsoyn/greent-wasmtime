var J = (w) => { var K = Symbol("k"), n = 1; class A { [K] = 4; go() { return this[K] + n; } } w.B = A; w.K = K; }; const w = {}; J(w); console.log(new w.B()[w.K], new w.B().go());
