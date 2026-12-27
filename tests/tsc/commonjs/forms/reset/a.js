exports = module.exports = {};
const re = exports.re = [];
const t = exports.t = {};
let R=0;
const add=(k)=>{ t[k]=R++; re.push(k); };
add("z");
add("a");
exports.n = R;
