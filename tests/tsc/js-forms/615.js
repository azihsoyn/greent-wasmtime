"use strict"; const O = Object; const o = O.freeze({ a: 1 }); try { o.a = 2; } catch (e) { console.log(e.message); } console.log(o);
