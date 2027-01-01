const f = () => { var F = require("node:url"), G = class { constructor(x) { this.u = (0, F.fileURLToPath)(x); } }; return new G("file:///a").u; }; console.log(f());
