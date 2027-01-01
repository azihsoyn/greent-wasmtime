// `||=` stores nothing if the getter gives a value.
const c = { n: 0, get f() { return 5; }, set f(v) { this.n++; } };
function P() { this.m = 0; } Object.defineProperty(P.prototype, "f", { get() { return 5; }, set(v) { this.m++; } });
const p = new P(); p.f ||= 9; c.f ||= 9; c.f &&= 7; console.log(p.m, c.n, p.f);
