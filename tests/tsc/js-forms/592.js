"use strict"; const o = Object.freeze({ a: { b: 1 } }); o.a.b = 2; console.log(o.a.b, Object.isFrozen(o.a)); try { o.a = 1; } catch (e) { console.log(e.message); }
