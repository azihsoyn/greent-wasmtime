class D { constructor() { this.a = [1]; } clone() { const c = Object.create(D.prototype, { ["k"]: { value: 5 } }); c.a = this.a.slice(); return c; } } const d = new D().clone(); console.log(d.k, d.a, d instanceof D);
function f(l) { return typeof l.map === "function"; } console.log(f([1]), f({}));
