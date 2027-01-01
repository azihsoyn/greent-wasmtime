const f = (v) => { try { setTimeout(v, 1); } catch (e) { console.log(e.name, e.code, e.message); } }; f(5); f(undefined);
