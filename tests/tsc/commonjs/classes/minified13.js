class V { constructor(v) { this.version = v; } } const f = (s) => s instanceof V ? s.version : s;
console.log(f("a"), f(new V("b")));
const g = (s) => new V(s instanceof V ? s.version : s).version;
console.log(g("a"));
