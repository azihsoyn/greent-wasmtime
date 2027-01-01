// `util.inherits` as the value of a file, where it may be missing.
try {
  const util = require("util");
  if (typeof util.inherits !== "function") throw "";
  module.exports = util.inherits;
} catch (e) {
  module.exports = require("./other.js");
}
