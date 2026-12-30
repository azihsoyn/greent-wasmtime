var _bind = Function.prototype.bind; const f = _bind.call(function (a, b) { return [this.q, a, b]; }, { q: 4 }, 1); console.log(f(2)); const h = { bind(t) { return "own"; } }; console.log(h.bind(1));
