function p() { return { q, r: q }; } try { p(); } catch (e) { console.log(e.message); } const q = 4; console.log(p());
