var J = (w) => { class Z { constructor() { this.a = () => 5; } get b() { return this.a; } } w.L = Z; }; const R = {}; J(R); const z = new R.L(); console.log(z.b(), z.b?.());
