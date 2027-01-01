const W = require("./w23"); const w = new W({ write(c, e, cb) { console.log("w", c, this === w); cb(); } }); w.write("a");
