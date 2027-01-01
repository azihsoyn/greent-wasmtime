const S = require("events"); class R extends S {} function f() { R.from = 3; } f(); console.log(R.from);
