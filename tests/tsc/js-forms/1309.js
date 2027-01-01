class P {} const J = (n) => { class A extends P { go() { return n; } static get is() { return n; } } return A; }; const A = J(3); console.log(new A().go(), A.is);
