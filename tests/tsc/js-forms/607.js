function* g() { yield c; } const it = g(); try { it.next(); } catch (e) { console.log(e.message); } const c = 1; console.log(g().next());
