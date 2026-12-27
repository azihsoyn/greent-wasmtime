// The places of properties of functions are remembered by name.
const show = (f) => { let s = ""; for (let i = 0; i < 3; i++) s += f.a + "," + f.b + "," + f.zz + ";"; return s; };
const f = () => 1, g = () => 2, h = () => 3, all = [f, g, h];
f.a = 1; f.b = 2; g.b = 3; g.a = 4;
console.log(all.map(show).join(" "));
for (let i = 0; i < 4; i++) for (const x of all) { x.a = (x.a ?? 0) + 1; x.b += i; }
console.log(all.map(show).join(" "), f, g, h);
delete f.a; console.log(show(f), "a" in f); f.a = "again"; console.log(show(f), Object.keys(f));
f.a = undefined; console.log(show(f), "a" in f, f);
const many = all[1]; for (let i = 0; i < 12; i++) many["k" + i] = i;
many.k3 += 100; many.k11 += 100; many.a = "x"; console.log(many.k3, many.k11, many.nope, show(many), Object.keys(many).length);
delete many.k3; many.k3 = "last"; console.log(many.k3, Object.keys(many).pop());
class A { static n = 1; static get twice() { return this.n * 2; } static set twice(v) { this.n = v / 2; } }
const as = [A, f]; for (const x of as) { x.n = 5; x.extra = "e"; } console.log(A.n, A.twice, A.extra, f.n, f.extra);
A.twice = 8; console.log(A.n, as[0].twice);
const o = { a: 1 }, p = { b: 2, a: 3 }; const r = [o, p, f];
for (let k = 0; k < 3; k++) for (const x of r) { x.a = k; x.c = (x.c ?? 10) + 1; } console.log(o, p, f.a, f.c);
console.log(as[1].name, as[1].length, all[2].name);
