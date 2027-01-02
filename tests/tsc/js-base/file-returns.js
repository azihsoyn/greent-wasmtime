var p = require("path");
const keep = 1;
if (p.nothing) { module.exports = p; return; }
let a = 5; const b = { c: a }; class K { m() { return f() + b.c; } }
console.log(g(), new K().m(), keep);
function f() { return a; } function g() { a++; return f(); }
for (const x of [1, 2, 3]) { if (x === 2) { console.log("leave", x); return g(); } console.log(x); }
console.log("not here");
