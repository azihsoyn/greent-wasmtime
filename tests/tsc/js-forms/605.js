const a = [1, 2, 3]; for (const x of a) { const g = () => y; if (x > 1) { try { g(); } catch (e) { console.log(e.message); } } const y = x; console.log(g()); }
