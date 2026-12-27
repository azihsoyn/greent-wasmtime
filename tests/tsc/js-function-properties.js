// Properties that a program gives to functions which it also uses as values,
// and timers that are cleared when there is none.
{ function mk(n) { const f = (...args) => args.length + n; f.info = "i" + n; return f; } const g = mk(1); console.log(g(1, 2), g.info, g); }
{ function mk(n) { const f = x => x + n; f.info = "i" + n; f.count = 0; return f; } const g = mk(1), h = mk(2); h.count++; h.count += 2; console.log(g(1), g.info, g.count, h.count, Object.keys(h), "info" in h, h.nope, g === g); }
{ function debounce(fn, ms) { let t = null; function debounced(...a) { clearTimeout(t); t = setTimeout(() => fn.apply(this, a), ms); } debounced.cancel = () => { clearTimeout(t); t = null; }; debounced.flush = function (x) { debounced.cancel(); return fn(x); }; return debounced; } const d = debounce(x => console.log("run", x), 5); d(1); d(2); setTimeout(() => { d(3); d.cancel(); console.log(typeof d.cancel, d.flush(9)); }, 30); }
{ const memo = fn => { const m = (x) => { if (!(x in m.cache)) m.cache[x] = fn(x); return m.cache[x]; }; m.cache = {}; return m; }; const sq = memo(x => { console.log("sq", x); return x * x; }); console.log(sq(4), sq(4), sq.cache); }
{ const app = Object.assign(x => x + 1, { version: "1.0", use(f) { this.used = (this.used || 0) + 1; return this; } }); console.log(app(1), app.version, app.use(1).use(2) === app, app.used); }
{ const list = []; for (const n of ["a", "b"]) { const f = () => n; f.info = n + n; list.push(f); } console.log(list.map(f => f.info), list[0](), list); }
{ function tag(fn, name) { fn.tag = name; return fn; } function a() { return 1; } const b = tag(a, "x"); console.log(b.tag, a.tag, b === a, a(), b()); delete a.tag; console.log(b.tag, "tag" in a); }
{ function wrap(o) { for (const k of Object.keys(o)) { const old = o[k]; if (typeof old === "function") { o[k] = (...a) => old(...a) + 1; o[k].original = old; } } return o; } const o = wrap({ f: x => x, n: 1 }); console.log(o.f(1), o.f.original(1), typeof o.f.original); }
{ const plugins = {}; function register(f) { f.id = Object.keys(plugins).length; plugins[f.id] = f; } register(() => "p0"); register(function two() { return "p1"; }); for (const k in plugins) console.log(k, plugins[k].id, plugins[k](), plugins[k].name); }
{ class A { on = null; set(f) { f.owner = this; this.on = f; } } const x = new A(); x.set(v => v * 2); console.log(x.on.owner === x, x.on(4)); }
{ const chalk = s => s; for (const c of ["red", "blue"]) chalk[c] = s => c + ":" + s; console.log(chalk("x"), chalk.red("y"), chalk["blue"]("z")); }
{ const e = function () { return e.x; }; e.x = 5; const { x: y } = e; console.log(e(), y, { ...e }, JSON.stringify({ e, x: e.x }), Object.entries(e)); }
{ let t = null; clearTimeout(t); console.log("a"); }
{ let t = null; clearTimeout(t); t = setTimeout(() => console.log("b"), 1); clearTimeout(t); t = null; console.log("a"); }
{ let t; clearTimeout(t); t = setTimeout(() => console.log("b"), 1); clearTimeout(t); t = undefined; console.log("a"); }
{ const o = { t: null }; clearTimeout(o.t); o.t = setInterval(() => { console.log("b"); clearInterval(o.t); o.t = null; }, 1); console.log("a"); }
{ class A { t = null; go() { clearTimeout(this.t); this.t = setTimeout(() => { this.t = null; console.log("x"); }, 1); } } const a = new A(); a.go(); a.go(); console.log("a"); }
{ function f(t) { clearTimeout(t); } f(null); f(undefined); f(); f(setTimeout(() => console.log("no"), 1)); f(5); f("7"); const t = setTimeout(() => {}, 1); console.log(typeof t, t.hasRef?.(), typeof t.unref); }
{ const t = setImmediate(() => console.log("no")); clearImmediate(t); clearImmediate(null); const u = JSON.parse("null"); clearInterval(u); clearImmediate(u); console.log("ok"); }
