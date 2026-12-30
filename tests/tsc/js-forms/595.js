"use strict"; const e = Object.freeze(Object.assign(Object.create(null), { A: 1 })); try { e.B = 1; } catch (x) { console.log(x.message); } console.log(e.A);
