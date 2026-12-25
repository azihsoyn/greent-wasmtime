console.log("b runs");
const { max } = Math;
const t = {};
for (const k of ["x", "y"]) t[k] = k.length;
const { p, q: [r] } = { p: 1, q: [2] };
let n = 0;
function g(x) { n++; return [t, p, r, max(x, n)]; } exports.g = g;
exports.k = require("./d").d();
