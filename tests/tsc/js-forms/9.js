const c = 31; let d; d = c === 39 ? 1 : c; console.log(d);
const f = (r, s) => { const m = r.exec(s); return m.map(x => x + "!"); }; console.log(f(/(a)(b)?/, "a"));
const t = RegExp.prototype.test.bind(/a/); setTimeout.call(null, function () { console.log("x"); }, 1);
