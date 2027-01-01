const o = { toString() { return "k"; } }; class K { toString() { return "k"; } } const m = { k: 7 }; console.log(m[new K()], m[o]);
