let c = 31; if (c > 40) c = 2; let d; d = c === 39 ? undefined : c; console.log(d);
const f = (r, s) => { const m = r.exec(s); return m.join("-"); }; console.log(f(/(a)(b)?/, "a"));
