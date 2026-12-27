// Methods of strings, patterns and arrays with values of any type.
{ function h(x) { var r = x ? /a/ : "b"; return "ab".split(r).length; } console.log(h(1), h(0)); }
{ function h(x) { var r = x ? /a/ : "b"; return "ab".replace(r, "-"); } console.log(h(1), h(0)); }
{ function h(x) { var r = x ? /a/ : "b"; return "ab".match(r)[0]; } console.log(h(1), h(0)); }
{ function h(x) { var r = x ? /a/ : "b"; return "ab".search(r); } console.log(h(1), h(0)); }
{ function h(x) { var r = x ? /a/ : "b"; return ["abcb".split(r, 1), "abab".replaceAll(x ? /a/g : "b", (m) => m + m)]; } console.log(h(1), h(0)); }
{ const r = (e, t) => Object.prototype.hasOwnProperty.call(e, t); const f = function () {}; f.x = 1; class A { constructor() { this.q = 1; } } console.log(r(f, "x"), r(f, "y"), r([1], 0), r([1], "1"), r({ a: 1 }, "a"), r(new A(), "q"), r("abc", 1), r(5, "a"), r(new Date(0), "x")); }
{ const r = (e, t) => Object.prototype.hasOwnProperty.call(e, t); console.log(r({ a: 1 }, "a"), r(JSON.parse("[1]"), "length")); }
{ var R = {}; function C(e, t, n, s) { var i = s; "string" == typeof s && (i = function () { return this[s](); }), e && (R[e] = i), t && (R[t[0]] = function () { return "<" + i.apply(this, arguments) + ">"; }), n && (R[n] = function () { return this.l() + i.apply(this, arguments); }); } C("Y", 0, 0, function () { return this.y + ""; }); C(0, ["YY", 2], 0, function () { return this.y % 100; }); C("M", ["MM", 2], "Mo", "month"); const o = { y: 2024, month() { return 3; }, l() { return "l"; } }; console.log(R.Y.call(o), R.YY.call(o), R.M.call(o), R.MM.call(o), R.Mo.call(o)); }
{ var R = { a() { return 1; } }, P = {}; function mk(e) { var t, s, i = e.match(/[ab]/g); for (t = 0, s = i.length; t < s; t++) R[i[t]] ? i[t] = R[i[t]] : i[t] = i[t] + "!"; return function (t) { var n, r = ""; for (n = 0; n < s; n++) r += "function" == typeof i[n] ? i[n].call(t, e) : i[n]; return r; }; } console.log((P.x = P.x || mk("abab"))({})); }
{ var a = "a b".split(" "); a[0] = 5; console.log(a); }
{ function f(s) { var a = s.split(" "); a[0] = 5; return a; } console.log(f("a b")); }
{ function f(s) { var a = s.split(" "); for (var i = 0; i < a.length; i++) a[i] = +a[i]; return a; } console.log(f("1 2")); }
{ var o = Object.keys({ a: 1 }); o.push(3); console.log(o); }
{ var o = [1, 2].map(String); o[0] = () => 1; console.log(typeof o[0], o[1]); }
{ var i = "ab".match(/[ab]/g); i[0] = 1; console.log(i); }
{ function f(s) { var i = s.match(/[ab]/g); i[0] = 1; return i; } console.log(f("ab")); }
{ function f(s) { var p = s.split(".").slice(1); p[0] = 5; return p; } console.log(f("a.b.c")); }
{ function f(s) { var p = s.split(".").filter(Boolean); for (var i = 0; i < p.length; i++) p[i] = parseInt(p[i], 10); return p; } console.log(f("1..2")); }
{ function f(xs) { var p = xs.slice(); p.sort((a, b) => a - b); p[0] = "x"; return [p, xs]; } console.log(f([3, 1])); }
{ function f() { var n = Array.prototype.slice.call(arguments); n[0] = 1; return n; } var s = "a b".split(" "); s[0] = 5; console.log(f("a", 2), s); }
{ function f(...a) { var n = a.slice(); n[0] = "z"; return n; } console.log(f(1, 2)); }
{ function f(q) { q.v = [1, 2]; var u = []; u.push("a"); return Array.prototype.slice.call(u).join("") + q.v.slice(0, 1); } var x = {}; console.log(f(x)); x.v[0] = "s"; console.log(x); }
{ function f(x) { return [/o/.exec(x), /1/.test(x)]; } console.log(f({}), f(12), f(null), f([1, "o"]), f(undefined)); }
{ function f(x) { return /o/.exec(x) ? 1 : 0; } console.log(f({ a: 1 }), f("o")); }
{ const r = { x: /1/ }; function f(o, x) { return o.x.test(x); } console.log(f(r, 21), f(r, {})); }
{ function f(x) { return "a1b".indexOf(x) + "a1b".includes(x) + "1".concat(x) + "a1b".startsWith(x) + "a1b1".lastIndexOf(x) + "abc".charAt(x) + "x".padStart(4, x) + "abc".slice(x); } console.log(f(1), f("b"), f(null)); }
{ function f(x) { return "a1b".indexOf(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "a1b".includes(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "1".concat(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "a1b".startsWith(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "a1b1".lastIndexOf(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "abc".charAt(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "x".padStart(4, x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "abc".slice(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "abc".substring(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "a1".repeat(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "abc".charCodeAt(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "abc".at(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "a1b".endsWith(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "a1b".split(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "a1b".replace(x,"q"); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "a1b".replace("a",x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "abc".padEnd(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "abc".substr(x,x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "abc".localeCompare(x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "1".padEnd(x,"ab"); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(x) { return "a1b".indexOf(x, x); } console.log(f(1), f("1"), f(null), f(undefined), f(true)); }
{ function f(o) { const g = (o.q ?? o.r).bind(o); return g(1); } console.log(f({ v: 1, r(x) { return this.v + x; } })); }
{ class A { constructor() { this.v = 3; } r(x) { return this.v + x; } } function f(o) { const g = (o.q ?? o.r).bind(o); return g(1); } console.log(f(new A())); }
{ class A { constructor() { this.v = 3; } r(x) { return this.v + x; } } function f(o) { const g = o.r; const h = g.bind(o); return h(1); } console.log(f(new A())); }
