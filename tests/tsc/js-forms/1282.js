var J = (w) => { class Z { #b; constructor() { this.#b = () => 5; } get b() { return this.#b; } } w.L = Z; }; const R = {}; J(R); console.log(new R.L().b());
