const E = {}; E.V = class extends Error { constructor(m) { super(m); } }; E.V.prototype.isJoi = true; const e = new E.V("m"); console.log(e.isJoi, e instanceof E.V, e.message);
