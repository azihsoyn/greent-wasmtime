"use strict"; const o = Object.freeze.call(null, { a: 1 }); try { o.a = 2; } catch (e) { console.log(e.message); } console.log(o);
