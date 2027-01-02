class Q { then() {} constructor(n) { this.n = n; } }
class F { value = 3; then() {} go(a, q = new Q(a)) { return [this.value, q.n]; } }
const f = new F(); const o = [f, 1][0]; console.log(o.go(1), o.go(2, new Q(5)), f.go(7));
function G(a, b = new Q(a).n, { c } = { c: new Q(9).n }, ...r) { return [this && this.k, a, b, c, arguments.length, r.length]; }
console.log(G.call({ k: 1 }, 2), new (function (x = new Q(3)) { this.x = x.n; })().x, ({ k: 4, G }).G(1, 2));
function H(a = new Q(1)) { return new.target === undefined ? "called" : a.n; } console.log(H(), typeof new H());
