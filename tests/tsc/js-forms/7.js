let code; if (Math.random() < 2) { const c = 31; code = c === 39 ? undefined : c; } console.log(code, code ? `${code}` : "");
const f = (s, r) => { const m = r.exec(s); if (m) return m.slice(1).map(v => v === void 0 ? "" : v); }; console.log(f("ab", /(a)(b)(c)?/));
var t = { setTimeout: function (h, ms) { var args = []; for (var i = 2; i < arguments.length; i++) args[i - 2] = arguments[i]; return setTimeout.apply(void 0, [h, ms].concat(args)); }, clearTimeout: function (h) { return clearTimeout(h); } }; t.setTimeout(function (a) { console.log("t", a); }, 1, 5); t.clearTimeout(t.setTimeout(function () { console.log("no"); }, 1));
const a = [1]; if (a.map) console.log("m"); const s = "x"; if (s.trim && !s.foo) console.log("t");
function X(fn) { this.f = fn; } X.prototype["@@t/step"] = function (acc, x) { return this.f(acc, x); }; var x = new X(function (a, b) { return a + b; }); console.log(x["@@t/step"](1, 2));
function k(...a) { return this.test(...a); } console.log(parseInt("3", 10));
