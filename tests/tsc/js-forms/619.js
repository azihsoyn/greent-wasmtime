"use strict"; const o = globalThis.Object.freeze({ a: 1 }); try { o.a = 2; } catch (e) { console.log(e.message); } console.log(o);
