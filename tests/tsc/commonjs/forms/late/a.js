if (process.argv.length > 90) { exports.mode = "x"; } else { exports.mode = "y"; } exports.f = function(){ const b=require("./b"); return b.g(); };
