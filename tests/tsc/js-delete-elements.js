{ const a = [3, 1, 2]; delete a[1]; console.log(a[1], a.length, a[0], a[2]); }
{ const a = ["x", "y"]; console.log(delete a[0], a[0], a.length, delete a[5], a.length, a.join("-")); }
{ const a = [{ n: 1 }, { n: 2 }]; for (let i = 0; i < a.length; i++) if (a[i].n === 1) delete a[i]; console.log(a.filter(Boolean), a.length); }
{ const o = { list: [1, 2, 3] }; delete o.list[2]; console.log(o.list[2], o.list.length); }
{ const a = [1, 2]; const i = -1; console.log(delete a[i], delete a[1.5], a); }
{ const seen = [true, false]; delete seen[0]; console.log(seen[0], seen[1]); const m = [[1], [2]]; delete m[0][0]; console.log(m[0][0], m[1][0], m[0].length); }
{ const { a, ...rest } = { a: 1, b: 2 }; const xs = [1.5, 2.5]; delete xs[0]; let s = 0; for (let i = 0; i < xs.length; i++) if (xs[i] !== undefined) s += xs[i]; console.log(s, rest); }
function f(x, k) { delete x[k]; return x[k]; } console.log(f([1, 2], 0), f({ a: 1 }, "a"), f([1, 2], "1"));
class Pool { constructor() { this.slots = [1, 2, 3]; this.names = ["a", "b"]; } drop(i) { delete this.slots[i]; delete this.names[i]; return this; } } const p = new Pool().drop(1); console.log(p.slots[1], p.names[1], p.slots.length, p.names[0]);
