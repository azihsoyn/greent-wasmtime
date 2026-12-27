// Loops that store in a variable from before, or in a var.
{ function f(o) { for (var q in o) console.log(q, o[q]); return q; } console.log(f({ a: 1, b: 2 }), f({})); }
{ function f(o) { var r = {}; for (var k in o) if (o.hasOwnProperty(k)) r[k] = o[k] * 2; for (var i = 0, k = [5, 6]; i < k.length; i++) r["x" + i] = k[i]; return r; } console.log(f({ a: 1 })); }
{ var k; for (k in { a: 1, b: 2 }) { if (k === "a") continue; console.log(k); } console.log(k); }
{ let x, y; for ([x, y] of [[1, 2], [3, 4]]) console.log(x + y); for ({ x, y = 9 } of [{ x: 5 }]) console.log(x, y); }
{ class A { run(xs) { for (this.r of xs) if (this.r > 1) break; return this.r; } } console.log(new A().run([1, 2, 3])); const o = {}; for (o.k in { p: 1, q: 2 }); console.log(o); }
{ for (var i of [1, 2, 3]) { setTimeout(() => console.log("t" + i), 0); } console.log(i); }
{ var fs = []; for (var j in [7, 8]) { fs.push(function () { return j; }); } console.log(fs.map(f => f())); }
{ outer: for (var a of [1, 2]) { for (var b of [1, 2]) { if (b === 2) continue outer; console.log(a, b); } } console.log(a, b); }
{ async function g(xs) { let s = 0, v; for await (v of xs) s += v; return s + v; } g([Promise.resolve(1), 2]).then(v => console.log(v)); }
{ function* h(o) { for (var k in o) yield k; } console.log([...h({ a: 1, b: 2 })]); var n = 0; for (var c of "abc") n += c.charCodeAt(0); console.log(n, c); }
