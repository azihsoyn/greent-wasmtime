function g(n) { k = n; } try { g(2); } catch (e) { console.log(e.message); } let k = 1; g(3); console.log(k);
