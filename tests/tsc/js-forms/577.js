const f = (a, b) => a == b; const s = Symbol("1"); console.log(f(1n, s), f(s, "Symbol(1)"), f(s, s), f({}, s), f(null, s));
