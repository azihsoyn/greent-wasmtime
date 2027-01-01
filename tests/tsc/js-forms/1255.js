var J = (w, G) => { var ot = class { #l = 1; parse(n) { return new G.M(); } go() { return this.#l; } }; w.M = ot; }; var R = {}; J(R, { M: Map }); console.log(new R.M().go(), new R.M().parse());
