function* g() { yield 1; yield 2; } const it = g(); it.then = (f) => f(9); it.__q = true; console.log(it.__q, "__q" in it, typeof it.then, [...it]); it.then(console.log);
