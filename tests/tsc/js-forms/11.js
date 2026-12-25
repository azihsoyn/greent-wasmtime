const c = 31; let d; d = c ? undefined : c; console.log(d);
function f(r) { return r.exec("ab"); } const m = f(/(a)(b)/); console.log(m.slice(1), m.length, m.index, m.concat([1]), m.indexOf("b"), Array.isArray(m), m.includes("a"));
