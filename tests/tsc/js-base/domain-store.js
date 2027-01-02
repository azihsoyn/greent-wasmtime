var d; function f() { if (!d) { d = require("domain"); } d.active = process.domain = null; return 1; } console.log(f());
