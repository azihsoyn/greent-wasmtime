// Methods of arrays, strings and numbers whose names are computed.
const run = (x, m, ...a) => x[m](...a);
console.log(run([1, 2, 3], "map", (x) => x * 2), run([3, 1, 2], "sort"), run([1, 2], "join", "+"), run([3, 4], "slice", 1));
console.log(run("a-b", "split", "-"), run("abc", "slice", 1), run("abc", "toUpperCase"), run(1.234, "toFixed", 1));
const up = true;
console.log("Ab"[up ? "toUpperCase" : "toLowerCase"](), [1, 2, 3][up ? "find" : "filter"]((x) => x > 1));
// They change the array.
const l = [1, 2];
for (const m of ["push", "unshift"]) l[m]("x");
console.log(l, l.length);
const n = [1, 2, 3, 4], fill = "fill", splice = "splice";
console.log(n[splice](2), n, n[fill](0), n[fill](7, 1), [5, 4, 3, 2][splice](1, 2, 8, 9));
const names = { reverse: 1, pop: 1 };
for (const m of Object.keys(names)) console.log(m, n[m]());
// A class with a method of the same name.
class Stack {
  constructor() { this.a = []; }
  push(x) { this.a.push(x); return "own"; }
}
for (const t of [new Stack(), []]) for (const m of ["push"]) console.log(t[m](1), t);
for (const m of ["nope", "trim"]) try { l[m](); } catch (e) { console.log(e.name); }
