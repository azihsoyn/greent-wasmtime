const a = [1, 2]; console.log(a[5], a[-1]); a[2] = 3; a[4] = 5; console.log(a.length, a[3]);
let x = a[9]; console.log(x); const m = {}; console.log(m.no, m.no?.deep);
let last; for (const v of a) if (v) last = v; console.log(last);
function opt(p, q) { return q === undefined ? "none" : q; } console.log(opt(1), opt(1, 2));
let n = 0; n = n + a[0]; console.log(n); const s = "abc"; console.log(s[1], s[9]);
for (const i in a) if (a[i]) console.log(i, a[i]);
const f = (o) => o.v ? o.v : -1; console.log(f({}), f({ v: 3 }));
