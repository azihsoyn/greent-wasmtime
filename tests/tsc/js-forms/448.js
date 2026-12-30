class E { emit(...r) { return r.length; } } const e = new E(); const k = "emit"; e[k] = e[k].bind(e); console.log(e.emit(1, 2, 3));
