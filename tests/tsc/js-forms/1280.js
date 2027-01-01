var J = (w) => { class Y { static #t = 1; static z = 2; static n() { return ++Y.#t; } } w.Y = Y; }; const R = {}; J(R); console.log(R.Y.n(), Object.keys(R.Y), R.Y, "z" in R.Y);
