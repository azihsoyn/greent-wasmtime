{ for (const level of ["log", "info"]) console[level]("hi", 1); }
{ for (const f of ["max", "min", "floor"]) console.log(Math[f](1.5, 2)); }
{ const ops = ["push", "pop", "shift"]; const a = [1, 2]; for (const o of ops) console.log(a[o](5), a); }
{ const s = "Hello"; for (const f of ["toUpperCase", "toLowerCase", "trim"]) console.log(s[f]()); }
{ const d = new Date(0); for (const p of ["FullYear", "Month", "Date"]) console.log(d["getUTC" + p]()); }
{ const m = new Map([["a", 1]]); for (const o of ["get", "has"]) console.log(m[o]("a")); const st = new Set([1]); console.log(st[1 ? "has" : "add"](1)); }
{ function call_6(x, name, ...args) { return x[name](...args); } console.log(call_6([3, 1, 2], "sort"), call_6("a,b", "split", ","), call_6({ f(x) { return x + 1; } }, "f", 1), call_6(new Map([[1, 2]]), "get", 1), call_6(12.345, "toFixed", 1)); }
{ const k = "nope"; try { [1][k](); } catch (e) { console.log(e.name); } try { "a"[k](); } catch (e) { console.log(e.name); } }
{ const list = Array.prototype.slice.call([1, 2, 3], 1); const h = Object.prototype.hasOwnProperty; console.log(list, h.call({ a: 1 }, "a")); }
{ var slice = Array.prototype.slice, toStr = Object.prototype.toString, hasOwn = Object.prototype.hasOwnProperty; function args_9() { return slice.call(arguments, 1); } console.log(args_9(1, 2, 3), toStr.call([]), toStr.call(null), hasOwn.call({ q: 1 }, "z")); const push = Array.prototype.push; const l = [1]; push.apply(l, [2, 3]); console.log(l); }
{ const lv = { a: "warn", b: "log" }; console[lv.b]("shown", { x: 1 }); const log = (level, ...m) => console[level === "x" ? "error" : "info"](m.join(" ")); log("y", "a", "b"); console.log(Math["ro" + "und"](2.5), Math[["sqrt", "abs"][0]](16)); try { console["zap"](1); } catch (e) { console.log(e.name); } }
{ const re = /a(b)/; for (const f of ["test", "exec"]) console.log(re[f]("ab")); const now = new Date(86400000); const unit = "Date"; now[`setUTC${unit}`](now[`getUTC${unit}`]() + 1); console.log(now.toISOString()); }
{ const table = { add: (a, b) => a + b, get: (a, b) => a * b }; for (const k of Object.keys(table)) console.log(k, table[k](2, 3)); class Store { constructor() { this.m = new Map(); } get(k) { return this.m.get(k) ?? "no"; } set(k, v) { this.m.set(k, v); return this; } } const s9 = new Store(); s9["set"]("a", 1); for (const f of ["get"]) console.log(s9[f]("a"), s9[f]("b")); }
{ function join_13() { return Array.prototype.concat.apply([], arguments); } console.log(join_13([1], [2, 3]), [].push.apply([], [1, 2])); }
