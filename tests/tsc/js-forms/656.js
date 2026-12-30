const EE = require("events"); const k = Object.assign(new EE(), { n: 5 }); k.n = 7; console.log(k.n); function f(x) { x.n = 8; } f(k); console.log(k.n);
