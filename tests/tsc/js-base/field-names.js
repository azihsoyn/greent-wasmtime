// Functions in fields have the names of these.
function f(k) { class L { v = k * 2; w = () => k; #p = function () {}; static s = () => 1; n() { return this.#p.name; } } return L; } const L = f(2), l = new L(); console.log(l, l.w.name, l.n(), L.s.name);
