function h() { return m(3); } try { h(); } catch (e) { console.log(e.message); } const m = (x) => x + 1, n = m(1); console.log(h(), n);
