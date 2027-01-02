const f = require("./f.js"); console.log(Object.keys(f), "twice" in f, f.hasOwnProperty("twice"), JSON.stringify(Object.entries(f).length)); for (const k in f) console.log(k); console.log(f);
const g = (h) => h.twice(4); console.log(g(f)); const o = { f }; console.log(o.f.twice(3), Object.keys(o.f));
