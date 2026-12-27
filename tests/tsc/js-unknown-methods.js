// Classes that extend errors, x++ of values that are not numbers, functions
// called on the spot with classes in them, and the methods of unknown values.
(function () {
  class L { i = 0.1; } const a = new L(); a.i = "0.1"; console.log(a.i++, a.i);
})();
(function () {
  class L { #i = 0.1; get i() { return this.#i; } set i(v) { this.#i = v; } } const a = new L(); console.log(a.i++, a.i, a.i--, a.i);
})();
(function () {
  function f(o, k) { return o[k]++; } const o = { a: 0.1, b: "0.7", c: 2 ** 53 }; console.log(f(o, "a"), f(o, "b"), f(o, "c"), o);
})();
(function () {
  let x = JSON.parse("0.1"); console.log(x++, x); let y = JSON.parse('"0.3"'); console.log(y--, y); const l = JSON.parse("[0.1]"); console.log(l[0]++, l[0]);
})();
(function () {
  class L { i = 0; n(s) { this.i++; return this.i++; } } new L().i = "x"; const l = new L(); l.i = 0.1; console.log(l.n(), l.i);
})();
(function () {
  const a = [1, 2, 3]; console.log(a.length--, a.length--, a);
})();
(function () {
  let z = JSON.parse("-0"); console.log(z++, z); let u; console.log(u++, u); let n = null; console.log(n++, n); let b = 5n; console.log(b++, b);
})();
(function () {
  class S { static #n = 0.1; static get n() { return S.#n; } static set n(v) { S.#n = v; } } S.n++; console.log(S.n++, S.n, S.n--, S.n, ++S.n); for (; S.n < 3; S.n++) console.log(S.n);
})();
(function () {
  class L { #s; #i = 0; constructor(s) { this.#s = s; } n() { this.#i++; return { v: this.#s.slice(this.#i++) }; } } const env = { find() { return bag; } }, bag = {}; function set(x, v) { env.find()[x] = v; } set("a", 1); set("b", "c"); console.log(bag, new L("abcd").n());
})();
(function () {
  let s = "5"; s++; console.log(s, typeof s); let b = true; const c = b++; console.log(b, c); const o = { t: "7" }; console.log(o.t--, o.t); let n = null; n++; console.log(n);
})();
(function () {
  const f = x => [x.substr(1, 2), x.substr(-2), x.substr(1), x.trimLeft(), x.trimRight()]; console.log(f(JSON.parse('" abcd "')), " xyz".substr(-2, 1)); function g(s, a, b) { return s.substr(a, b); } console.log(g("hello", 1, 3), g("hello", -3, 2), g("hello", 2));
})();
(function () {
  const f = (x, m, ...a) => x[m](...a); for (const [m, ...a] of [["substr", 1, 2], ["codePointAt", 1], ["localeCompare", "b"], ["normalize"], ["at", -1], ["match", /b/], ["search", "c"], ["replaceAll", "a", "z"], ["concat", "x"], ["split", ""], ["isWellFormed"]]) { try { console.log(m, f("abcd", m, ...a)); } catch (e) { console.log(m, e.message); } }
})();
(function () {
  console.log(" a ".trimLeft() + "|", " a ".trimRight() + "|", "a\ud800b".isWellFormed(), "a😀".isWellFormed(), "a\ud800b😀".toWellFormed(), "x\udc00".isWellFormed()); console.log([1, 2, 1, 2].lastIndexOf(2, 2), [1, 2, 1, 2].lastIndexOf(1, -3), [1, 2].lastIndexOf(1, undefined), [1, 2].lastIndexOf(2, 9), [1].lastIndexOf(1, -5), [1, 2].lastIndexOf(2));
})();
(function () {
  const l = JSON.parse('[1234.5, "x", null, [2000]]'); console.log(l.toLocaleString(), l[0].toLocaleString(), l[1].toLocaleString()); try { l.with(9, 1); } catch (e) { console.log(e.name, e.message); }
})();
(function () {
  class V { with(x) { return "own " + x; } substr() { return "s"; } toSorted() { return 1; } } const f = v => [v.with(1), v.substr(1), v.toSorted()]; console.log(f(new V())); const o = { with: x => x + 1, normalize() { return this.k; }, k: 4 }; const g = v => v.normalize(); console.log(o.with(1), g(o), g("e\u0301").length);
})();
{ const x = JSON.parse('"abca"'); const r = x.at(-1); console.log('at(-1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'at(-1)', f(x, "at", -1), x); }
{ const x = JSON.parse('"abca"'); const r = x.charAt(1); console.log('charAt(1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'charAt(1)', f(x, "charAt", 1), x); }
{ const x = JSON.parse('"abca"'); const r = x.charAt(); console.log('charAt()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'charAt()', f(x, "charAt"), x); }
{ const x = JSON.parse('"abca"'); const r = x.charCodeAt(9); console.log('charCodeAt(9)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'charCodeAt(9)', f(x, "charCodeAt", 9), x); }
{ const x = JSON.parse('"abca"'); const r = x.codePointAt(9); console.log('codePointAt(9)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'codePointAt(9)', f(x, "codePointAt", 9), x); }
{ const x = JSON.parse('"abca"'); const r = x.concat(1,null); console.log('concat(1,null)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'concat(1,null)', f(x, "concat", 1,null), x); }
{ const x = JSON.parse('"abca"'); const r = x.endsWith("b",2); console.log('endsWith("b",2)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'endsWith("b",2)', f(x, "endsWith", "b",2), x); }
{ const x = JSON.parse('"abca"'); const r = x.includes("a",1); console.log('includes("a",1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'includes("a",1)', f(x, "includes", "a",1), x); }
{ const x = JSON.parse('"abca"'); const r = x.indexOf("a",1); console.log('indexOf("a",1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'indexOf("a",1)', f(x, "indexOf", "a",1), x); }
{ const x = JSON.parse('"abca"'); const r = x.indexOf("a",-3); console.log('indexOf("a",-3)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'indexOf("a",-3)', f(x, "indexOf", "a",-3), x); }
{ const x = JSON.parse('"abca"'); const r = x.lastIndexOf("a",2); console.log('lastIndexOf("a",2)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'lastIndexOf("a",2)', f(x, "lastIndexOf", "a",2), x); }
{ const x = JSON.parse('"abca"'); const r = x.lastIndexOf("a"); console.log('lastIndexOf("a")', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'lastIndexOf("a")', f(x, "lastIndexOf", "a"), x); }
{ const x = JSON.parse('"abca"'); const r = x.normalize(); console.log('normalize()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'normalize()', f(x, "normalize"), x); }
{ const x = JSON.parse('"abca"'); const r = x.normalize("NFD"); console.log('normalize("NFD")', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'normalize("NFD")', f(x, "normalize", "NFD"), x); }
{ const x = JSON.parse('"abca"'); const r = x.padEnd(7,"xy"); console.log('padEnd(7,"xy")', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'padEnd(7,"xy")', f(x, "padEnd", 7,"xy"), x); }
{ const x = JSON.parse('"abca"'); const r = x.search("c"); console.log('search("c")', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'search("c")', f(x, "search", "c"), x); }
{ const x = JSON.parse('"abca"'); const r = x.slice(-2); console.log('slice(-2)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'slice(-2)', f(x, "slice", -2), x); }
{ const x = JSON.parse('"abca"'); const r = x.slice("1"); console.log('slice("1")', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'slice("1")', f(x, "slice", "1"), x); }
{ const x = JSON.parse('"abca"'); const r = x.slice(1,undefined); console.log('slice(1,undefined)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'slice(1,undefined)', f(x, "slice", 1,undefined), x); }
{ const x = JSON.parse('"abca"'); const r = x.split(""); console.log('split("")', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'split("")', f(x, "split", ""), x); }
{ const x = JSON.parse('"abca"'); const r = x.split(/b/,1); console.log('split(/b/,1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'split(/b/,1)', f(x, "split", /b/,1), x); }
{ const x = JSON.parse('"abca"'); const r = x.split(); console.log('split()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'split()', f(x, "split"), x); }
{ const x = JSON.parse('"abca"'); const r = x.startsWith("b",1); console.log('startsWith("b",1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'startsWith("b",1)', f(x, "startsWith", "b",1), x); }
{ const x = JSON.parse('"abca"'); const r = x.substr(1,2); console.log('substr(1,2)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'substr(1,2)', f(x, "substr", 1,2), x); }
{ const x = JSON.parse('"abca"'); const r = x.substr(-2); console.log('substr(-2)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'substr(-2)', f(x, "substr", -2), x); }
{ const x = JSON.parse('"abca"'); const r = x.substring(3,1); console.log('substring(3,1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'substring(3,1)', f(x, "substring", 3,1), x); }
{ const x = JSON.parse('"abca"'); const r = x.substring("1"); console.log('substring("1")', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'substring("1")', f(x, "substring", "1"), x); }
{ const x = JSON.parse('"abca"'); const r = x.toLocaleUpperCase(); console.log('toLocaleUpperCase()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'toLocaleUpperCase()', f(x, "toLocaleUpperCase"), x); }
{ const x = JSON.parse('"abca"'); const r = x.trimLeft(); console.log('trimLeft()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'trimLeft()', f(x, "trimLeft"), x); }
{ const x = JSON.parse('"abca"'); const r = x.trimRight(); console.log('trimRight()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'trimRight()', f(x, "trimRight"), x); }
{ const x = JSON.parse('"abca"'); const r = x.isWellFormed(); console.log('isWellFormed()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'isWellFormed()', f(x, "isWellFormed"), x); }
{ const x = JSON.parse('"abca"'); const r = x.toWellFormed(); console.log('toWellFormed()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'toWellFormed()', f(x, "toWellFormed"), x); }
{ const x = JSON.parse('"abca"'); const r = x.valueOf(); console.log('valueOf()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('"abca"'); console.log("by name", 'valueOf()', f(x, "valueOf"), x); }
{ const x = JSON.parse('"abca"'); const r = x.length; console.log('length', r, x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.copyWithin(0,1); console.log('copyWithin(0,1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'copyWithin(0,1)', f(x, "copyWithin", 0,1), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.fill(7); console.log('fill(7)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'fill(7)', f(x, "fill", 7), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.fill(7,1,2); console.log('fill(7,1,2)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'fill(7,1,2)', f(x, "fill", 7,1,2), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.includes(3,3); console.log('includes(3,3)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'includes(3,3)', f(x, "includes", 3,3), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.indexOf(3,1); console.log('indexOf(3,1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'indexOf(3,1)', f(x, "indexOf", 3,1), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.indexOf(3,3); console.log('indexOf(3,3)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'indexOf(3,3)', f(x, "indexOf", 3,3), x); }
{ const x = JSON.parse('[1,3,1,3]'); const r = x.indexOf(1,-2); console.log('indexOf(1,-2)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,1,3]'); console.log("by name", 'indexOf(1,-2)', f(x, "indexOf", 1,-2), x); }
{ const x = JSON.parse('[1,3,1,3]'); const r = x.lastIndexOf(3,1); console.log('lastIndexOf(3,1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,1,3]'); console.log("by name", 'lastIndexOf(3,1)', f(x, "lastIndexOf", 3,1), x); }
{ const x = JSON.parse('[1,3,1,3]'); const r = x.lastIndexOf(3); console.log('lastIndexOf(3)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,1,3]'); console.log("by name", 'lastIndexOf(3)', f(x, "lastIndexOf", 3), x); }
{ const x = JSON.parse('[1,3,1,3]'); const r = x.lastIndexOf(1,-3); console.log('lastIndexOf(1,-3)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,1,3]'); console.log("by name", 'lastIndexOf(1,-3)', f(x, "lastIndexOf", 1,-3), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.join(undefined); console.log('join(undefined)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'join(undefined)', f(x, "join", undefined), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.join(""); console.log('join("")', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'join("")', f(x, "join", ""), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.flat(); console.log('flat()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'flat()', f(x, "flat"), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.toReversed(); console.log('toReversed()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'toReversed()', f(x, "toReversed"), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.toSorted(); console.log('toSorted()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'toSorted()', f(x, "toSorted"), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.toSorted((a,b)=>b-a); console.log('toSorted((a,b)=>b-a)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'toSorted((a,b)=>b-a)', f(x, "toSorted", (a,b)=>b-a), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.toSpliced(1,1,9,8); console.log('toSpliced(1,1,9,8)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'toSpliced(1,1,9,8)', f(x, "toSpliced", 1,1,9,8), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.with(1,5); console.log('with(1,5)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'with(1,5)', f(x, "with", 1,5), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.with(-1,5); console.log('with(-1,5)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'with(-1,5)', f(x, "with", -1,5), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.splice(1); console.log('splice(1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'splice(1)', f(x, "splice", 1), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.splice(-1,1,4); console.log('splice(-1,1,4)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'splice(-1,1,4)', f(x, "splice", -1,1,4), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.splice(1,1); console.log('splice(1,1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'splice(1,1)', f(x, "splice", 1,1), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.unshift(4,5); console.log('unshift(4,5)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'unshift(4,5)', f(x, "unshift", 4,5), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.push(4,5); console.log('push(4,5)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'push(4,5)', f(x, "push", 4,5), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.sort(); console.log('sort()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'sort()', f(x, "sort"), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.sort((a,b)=>b-a); console.log('sort((a,b)=>b-a)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'sort((a,b)=>b-a)', f(x, "sort", (a,b)=>b-a), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.reverse(); console.log('reverse()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'reverse()', f(x, "reverse"), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.toString(); console.log('toString()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'toString()', f(x, "toString"), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.toLocaleString(); console.log('toLocaleString()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'toLocaleString()', f(x, "toLocaleString"), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.slice("1"); console.log('slice("1")', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'slice("1")', f(x, "slice", "1"), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.slice(-2,-1); console.log('slice(-2,-1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'slice(-2,-1)', f(x, "slice", -2,-1), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.shift(); console.log('shift()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'shift()', f(x, "shift"), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.pop(); console.log('pop()', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'pop()', f(x, "pop"), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.concat([4],5); console.log('concat([4],5)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'concat([4],5)', f(x, "concat", [4],5), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.at("1"); console.log('at("1")', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'at("1")', f(x, "at", "1"), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.find(x=>x>1); console.log('find(x=>x>1)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'find(x=>x>1)', f(x, "find", x=>x>1), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.reduce((a,b)=>a+b); console.log('reduce((a,b)=>a+b)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'reduce((a,b)=>a+b)', f(x, "reduce", (a,b)=>a+b), x); }
{ const x = JSON.parse('[1,3,2]'); const r = x.some(x=>x>2); console.log('some(x=>x>2)', r, x); }
{ const f = (x, m, ...a) => x[m](...a); const x = JSON.parse('[1,3,2]'); console.log("by name", 'some(x=>x>2)', f(x, "some", x=>x>2), x); }
