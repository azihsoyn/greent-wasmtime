"use strict"; for (const k of ["freeze", "seal"]) { const o = Object[k]({ a: 1 }); try { o.a = 2; delete o.a; } catch (e) { console.log(e.message); } console.log(o); }
