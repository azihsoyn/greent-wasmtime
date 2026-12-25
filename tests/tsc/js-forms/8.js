const c = 31; const d = c === 39 ? undefined : c; console.log(d);
const f = (r, s) => { const m = r.exec(s); return m.slice(1); }; console.log(f(/(a)(b)?/, "a"));
function pl(k, l) { var r = [], i = 0; while (i < l.length) { r.push(l[i][k]); i++; } return r; } var a = function (x, y) { }, b = function (x) { }; console.log(pl("length", [a, b]), pl("length", ["abc"]));
function X(fn) { this.f = fn; } X.prototype["a-b"] = function (acc, x) { return this.f(acc, x); }; X.prototype.c = function () { return this["a-b"](2, 3); }; var x = new X(function (a, b) { return a + b; }); console.log(x.c(), typeof x["a-b"], x["a-c"]);
const t = RegExp.prototype.test; console.log(parseInt.apply(null, ["3", 10]));
function k() { return this.x; } console.log(parseInt.call(null, "3", 10));
