// Functions that use variables declared after them, and locals with the names of a module's variables.
{ function g() { var o = { f: function () { return t; } }, t = 1; return o.f(); } console.log(g()); }
{ function g() { var o = { f: function () { return t; } }; var t = 1; return o.f(); } console.log(g()); }
{ function g() { var o = { f() { return t; } }, t; t = 2; return o.f(); } console.log(g()); }
{ function g() { var even = function (n) { return n === 0 || odd(n - 1); }, odd = function (n) { return n !== 0 && even(n - 1); }; return even(10); } console.log(g()); }
{ function g() { var get = () => [a, b], a, b = "x"; var first = get(); a = { k: 1 }; return [first, get()]; } console.log(g()); }
{ function g() { var log = [], push = function (x) { log.push(x + base); }, base = 10; [1, 2].forEach(push); base = 20; push(1); return log; } console.log(g()); }
{ const m = (function (exports) { exports.a = 1; const module = { exports }; return module; })({}); console.log(m); const { exports } = { exports: 3 }; console.log(exports); }
{ function g() { var f = () => t; console.log(f()); var t = 1; console.log(f()); } g(); }
{ function g() { function f() { return s + "!"; } console.log(f()); var s = "a"; return f(); } console.log(g()); }
{ function g() { var r = [1].map(function () { return typeof n; }), n = 5; return r + n; } console.log(g()); }
