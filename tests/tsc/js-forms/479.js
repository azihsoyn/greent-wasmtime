const g = function (a, b) { return [this.q, a, b]; }; const f = g.bind({ q: 4 }, 1); console.log(f(2)); function bind() { return 3; } console.log(bind());
