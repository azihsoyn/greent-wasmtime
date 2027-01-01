const u = require("util"); var debug; if (u && u.debuglog) { debug = u.debuglog("a"); } else { debug = function () {}; } debug("k"); console.log("ok");
