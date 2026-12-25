// A folder with a `package.json`, `exports["default"]`, and methods that a
// file replaces in an instance of another file's class.
const differ = require("./differ");
console.log(differ.same(1, "1"), differ.same(2, 2), differ.loose.equals("3", 3));
