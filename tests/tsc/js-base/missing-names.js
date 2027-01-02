// What Node's modules do not have is `undefined`.
const util = require("util"), path = require("path"), os = require("node:os"), { nothing } = require("fs");
console.log(typeof util.nothing, util.nothing, typeof nothing, typeof os.nothing);
if (path.nothing) console.log("there"); else console.log("not");
console.log(path.nothing === undefined, typeof util.format, util.nothing ? 1 : 2);
