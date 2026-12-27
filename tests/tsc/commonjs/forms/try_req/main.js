let b;
try { b = require("./b"); } catch (e) { b = null; } console.log(b.g());
let z;
try { z = require("nope-x"); } catch (e) { z = 0; } console.log(z);
