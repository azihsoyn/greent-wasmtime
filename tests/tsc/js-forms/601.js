"use strict"; const { freeze } = Object; const o = freeze({ a: 1 }); try { o.a = 2; } catch (e) { console.log(e.message); } console.log(o);
