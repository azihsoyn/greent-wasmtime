function g() { return a.b + a["c"] + typeof a; } try { g(); } catch (e) { console.log(e.message); } const a = { b: 1, c: 2 }; console.log(g());
