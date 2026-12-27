let b;
const f = () => { if (!b) b = require("./b"); return b; };
console.log("start");
console.log(f().g(2), f().k);
const { h } = require("./c");
console.log(h());
console.log(require("./b") === b);
