class B { constructor() { this.v = 1; } read(t) { return this === undefined ? "none" : this.v + t; } }
class M { constructor() { this.q = 1; } map(f) { return f(this.q); } read(x) { return x; } each(f, t) { return [3].map(f, t); } }
const b = new B(); console.log([1].map(b.read, b)); console.log(new M().map((x) => x), new M().each(b.read, b), new M().each(function (x) { return this.v + x; }, b));
function go(l, f, t) { return l.map(f, t); } console.log(go([1], b.read, b), go(new M(), (x) => x + 1, 5));
