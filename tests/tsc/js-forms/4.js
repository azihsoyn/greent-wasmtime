const [a, b] = [...["x"], ["y"]]; let code; const s = "\u001b[31m"; const m = /\[(?<c>\d+)m/.exec(s) || { groups: {} }; if (m.groups.c !== undefined) { const c = Number.parseFloat(m.groups.c); code = c === 39 ? undefined : c; } console.log(code, code ? `${code}` : "");
const f = (c) => { let d; d = c === 39 ? undefined : c; return d; }; console.log(f(3));
exports.types = Object.create(null); exports.lookup = lookup; fillMaps(exports.types); function lookup(p) { return exports.types[p] || false; } function fillMaps(types) { var pr = ["nginx", undefined, "iana"]; Object.keys({ a: 1, b: 2 }).forEach(function each(t) { var e = { a: ["x"], b: ["y", "x"] }[t]; for (var i = 0; i < e.length; i++) { var x = e[i]; if (types[x]) { var from = pr.indexOf(types[x]); if (from > 3) continue; } types[x] = t; } }); } console.log(lookup("x"), lookup("q"));
var addIndex = (function (fn) { return fn; })(function addIndex(fn) { return function () { var idx = 0; var list = arguments[arguments.length - 1]; var args = Array.prototype.slice.call(arguments, 0); args[0] = function () { var r = fn.apply(this, [arguments[0], idx]); idx += 1; return r; }; return args[0](list); }; }); console.log(addIndex((a, i) => [a, i])(1, 2));
class A { constructor() { this.c = 1; } parse(x) { return x; } } const mk = (d) => new A(d); const z = { o: mk, s: { min: (n) => n } }; exports.z = z; console.log(z.o({}).parse(3), z.s.min(2));
class Iterator { constructor(x) { this.x = x; } } console.log(new Iterator(2).x);
var h = globalThis.Hx; var o = { log: function (x) { console.log(x); } }; o.log(1);
const t = RegExp.prototype.test; console.log(parseInt.call(null, "3", 10));
function k(...a) { return this.test(...a); } console.log(parseInt.call(null, "3", 10));
