{ const o = { length: 2, 0: "a", 1: "b" }; console.log(Array.prototype.map.call(o, (x) => x + "!")); }
{ const o = { length: 2, 0: "a", 1: "b" }; console.log(Array.prototype.join.call(o, "-"), Array.prototype.slice.call(o)); }
{ console.log(Array.prototype.join.call("abc", "-")); }
{ console.log(Array.prototype.slice.call("abc"), [].slice.call("abc", 1)); }
{ console.log(Array.prototype.filter.call("a1b2", (c) => c > "9"), Array.prototype.every.call("abc", (c) => c < "d")); }
{ console.log(Array.prototype.reverse.call([1, 2]), Array.prototype.indexOf.call([1, 2], 2), Array.prototype.concat.apply([], [[1], [2]])); }
{ const s = new Set([1]); Array.prototype.forEach.call([5], (x) => s.add(x)); console.log(s); }
{ console.log(Array.prototype.map.call("abc", (c) => c + c), Array.prototype.map.call(new Uint8Array([1, 2]), (x) => x * 200)); const xs = [3, 4]; console.log(Array.prototype.map.call(xs, (x, i) => x * i), Array.prototype.includes.call("abc", "b")); }
{ const m = /(a)(b)?/.exec("xa"); console.log(Array.prototype.slice.call(m, 1), Array.prototype.join.call(m, "|"), Array.prototype.map.call(5, (x) => x), String.prototype.slice.call("abc", 1)); }
{ try { Array.prototype.map.call(null, (x) => x); } catch (e) { console.log(e.name); } console.log(Array.prototype.some.call(new Map([[1, 2]]), (x) => true), Array.prototype.forEach.call({ length: 1, 0: "z" }, (x, i) => console.log(x, i))); }
function f() { return Array.prototype.slice.call(arguments, 1).concat([].map.call(arguments, (x) => x * 2)); } console.log(f(1, 2, 3));
const slice = Array.prototype.slice; function g() { const a = slice.call(arguments); return a.length; } console.log(g(1, 2), slice.call({ length: 1, 0: 5 }), [].reduce.call("abc", (a, b) => b + a));
