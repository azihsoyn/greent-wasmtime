// `var exports = module.exports = f`, which declares the parameter of the file again.
const f = require("./f.js");
console.log(f(2), f.twice(4), Object.keys(f));
