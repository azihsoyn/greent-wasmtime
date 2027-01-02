function G(a = this.k, { c } = { c: this.k + 1 }) { return [a, c]; } console.log(G.call({ k: 1 }), G.call({ k: 1 }, 5));
class F { value = 3; then() {} go(a = this.value, b = () => this.value) { return [a, b()]; } } const o = [new F(), 1][0]; console.log(o.go(), o.go(1));
const p = { k: 7, m(a = this.k) { return a; }, *g(a = this.k) { yield a; yield this.k; } }; console.log(p.m(), [...p.g()]);
function R(a = 1, ...r) { return arguments.length + r.length; } console.log(R(), R(1, 2, 3));
function S({ c } = { c: 9 }, ...r) { return [c, arguments.length, r.length]; } console.log(S(), S({ c: 1 }, 2, 3));
console.log(G.length, R.length, F.prototype.go.length);
