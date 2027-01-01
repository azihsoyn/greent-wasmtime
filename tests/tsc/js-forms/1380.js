class E extends Error { constructor(m) { super(m); this.q = 1; } } const g = () => { E.code = "E1"; }; g(); console.log(E.code, new E("x").q);
