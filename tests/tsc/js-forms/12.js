const c = 31; let d; d = c === 39 ? "a" : c; console.log(d);
exports.lookup = lookup; exports.types = Object.create(null); fill(exports.types); function lookup(path) { return exports.types[path]; } function fill(t) { t["html"] = "a/b"; } function ct(s) { var m = s.indexOf("/") === -1 ? exports.lookup(s) : s; return m; } console.log(ct("html"));
var l = ["debug", "info", "warn", "error"]; function f(m) { return console[m]; } console.log(typeof f(l[0]), typeof f("nope"));
