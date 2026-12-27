if (process.env.NOPE_X) { module.exports = require("./b"); } else { module.exports = require("./c"); } console.log(module.exports.n);
