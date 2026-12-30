const { a: u, b: w = 2 } = (() => { try { return s(); } catch (e) { console.log(e.message); return { a: 1 }; } })(); function s() { return u; } console.log(s(), w);
