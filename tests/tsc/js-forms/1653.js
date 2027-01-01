const f = (v) => { try { console.log([3, 1, 2].sort(v)); } catch (e) { console.log(e.name, e.message); } }; f(5); f(undefined); f(null);
