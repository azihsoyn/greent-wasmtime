function enc(func, that) { const wrapped = _e.bind(that); wrapped.unwrappedName = func.name; return wrapped; function _e(err, cb) { return [this.k, err, cb]; } }
const w = enc(function zed() {}, { k: 1 }); console.log(w.length, w.name, w.unwrappedName, w(1, 2)); const S = {}; S.after = w; console.log(S.after.length, S.after.name);
function plain(a, b, c) { return [this, a, b, c]; } const p = plain.bind(5); console.log(p.length, p.name); const q = plain.bind(0, 1); q.extra = 1; console.log(q.length, q.name, q.extra);
const arr = (x, y) => x; const r = arr.bind(null); r.z = 1; console.log(r.length, r.name); const rr = r.bind(null, 1); rr.z = 2; console.log(rr.length, rr.name);
const o = { m(a, b) { return this; } }; const om = o.m.bind(o); om.u = 1; console.log(om.length, om.name, om() === o); const pass = (f) => [f.length, f.name]; console.log(pass(w), pass(q), pass(om), pass(o.m.bind(o))); console.log(pass(async () => { throw 1; }));
