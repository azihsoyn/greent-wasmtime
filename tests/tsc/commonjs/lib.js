const path = require("path");
let n = 0;
function twice(x) { n++; return x * 2; }
class K { hi() { return "hi"; } }
module.exports = { twice, K, count: () => n, base: p => path.basename(p) };
