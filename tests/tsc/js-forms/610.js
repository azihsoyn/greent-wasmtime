const s = () => { n++; return n; }; try { s(); } catch (e) { console.log(e.message); } let n = 1; console.log(s(), s());
