const { randomBytes, randomFillSync, randomInt } = require("crypto"); randomBytes(4, (e, b) => { console.log(e, b.length); randomInt(3, (e, n) => console.log(e, n < 3)); }); console.log("first");
