const u = require("url"); const x = new (u.URL || URL)("http://a/b"); console.log(x.pathname); const U = u.URL || URL; console.log(new U("http://a/c").pathname);
