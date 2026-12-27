// Functions stay the same when a library with types keeps them.
const { EventEmitter } = require("events");
{ const bus = new EventEmitter(); let n = 0; function sub(f) { bus.on("c", f); return () => bus.off("c", f); } const off = sub((s, p, a) => { n++; }); bus.emit("c", 1, 2, 3); off(); bus.emit("c", 1, 2, 3); console.log(n, bus.listenerCount("c")); }
{ class Store { constructor() { this.bus = new EventEmitter(); } listen(f) { this.bus.on("x", f); return f; } has(f) { return this.bus.listeners("x").includes(f) || this.bus.listeners("x").some(g => g === f); } } const s = new Store(); const f = s.listen(a => a); console.log(s.has(f), s.has(x => x), s.bus.listeners("x")[0] === f); }
{ const fs = []; function add(f) { fs.push(f); } const a = x => x, b = (x, y) => y; add(a); add(b); console.log(fs.indexOf(b), fs.includes(a), fs.lastIndexOf(a), a === b, fs[0] === a, fs[1] == b, a !== b); }
{ const e = new EventEmitter(); const log = []; const once = f => e.once("a", f), no = f => e.removeListener("a", f); const p = v => log.push("p" + v), q = () => log.push("q"); once(p); once(q); no(p); e.emit("a", 1); e.emit("a", 2); console.log(log); }
{ const m = new Map(), s = new Set(); function reg(f, v) { m.set(f, v); s.add(f); } const f = (a, b) => a, g = () => 1; reg(f, 1); reg(g, 2); console.log(m.get(f), m.get(g), s.has(f), s.delete(f), s.size); }
