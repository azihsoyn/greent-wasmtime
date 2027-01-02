const d = require("domain").create(); const f = d.bind(function (x) { return [this.k, x]; }); console.log(f.call({ k: 1 }, 3));
