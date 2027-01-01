var J = (w) => { class Y { static #t = 1; static create() { Y.#t++; return Y.#t; } } w.L = () => Y.create(); }; const R = {}; J(R); console.log(R.L(), R.L()); const Q = {}; J(Q); console.log(Q.L());
