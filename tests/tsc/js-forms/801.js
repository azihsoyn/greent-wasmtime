const N = Symbol.for("newline"); const p = (t) => { const r = JSON.parse(t); if (r && typeof r === "object") r[N] = 1; return r; }; console.log(p("[1]"));
