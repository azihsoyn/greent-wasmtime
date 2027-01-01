var J = (w, G) => { var ot = class { #l = 1; parse(n) { return new G.M(); } }; w.M = ot; }; var R = {}; J(R, { M: Map }); console.log(new R.M().parse());
