class N extends Error { get name() { return "Q"; } } const e = new N("x"); console.log(e.toString(), `${e}`, e + ""); try { throw e; } catch (x) { console.log(x.name); }
