const t = (f) => { try { console.log("no error", f()); } catch (e) { console.log(e.name); } }; const f = (x = y, y) => x; t(() => f()); t(() => f(1));
