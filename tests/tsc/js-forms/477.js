function g(a, b) { return [this.q, a, b]; } const f = g.bind({ q: 4 }, 1); console.log(f(2)); const h = { bind(t) { return "own"; } }; console.log(h.bind(1));
