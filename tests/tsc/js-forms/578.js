const f = () => x; try { f(); } catch (e) { console.log(e.name, e.message); } const x = 1; console.log(f());
