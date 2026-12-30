"use strict"; var o = Object.freeze({ a: 1 }); try { (function () { "use strict"; o.a = 2; })(); } catch (e) { console.log(e.name, e.message); } console.log(o.a);
