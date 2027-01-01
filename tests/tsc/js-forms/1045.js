const f = function g() { try { g = 1; } catch (e) { console.log(e.name); } return typeof g; }; console.log(f());
