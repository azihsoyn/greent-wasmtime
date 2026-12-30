for (let i = 0; i < 2; i++) { const f = () => y; try { f(); } catch (e) { console.log(i, e.message); } const y = i; console.log(f()); }
