const S = require("stream"); class R extends S {} function f() { R.zz = 3; } f(); console.log(R.zz);
