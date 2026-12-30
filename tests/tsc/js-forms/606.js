const o = { m() { return k; } }; try { o.m(); } catch (e) { console.log(e.message); } let k = 2; console.log(o.m()); k = 3; console.log(o.m());
