class A { static #v = 1; static set v(x) { A.#v = x; } static get v() { return A.#v; } } class B extends A {} const put = (c, x) => { c.v = x; return c.v; }; console.log(put(A, 5), put(B, 6), A.v);
