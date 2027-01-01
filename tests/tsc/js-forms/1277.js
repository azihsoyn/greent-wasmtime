var J = (w) => { class Y { static #t = 1; static create() { Y.#t++; return Y.#t; } } class Z { constructor() { this.b = Y.create(); } } w.L = Z; }; const R = {}; J(R); console.log(new R.L().b);
