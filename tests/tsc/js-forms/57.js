const a = { v: 1, set w(x) { this.v = x; } }; const b = {}; Object.setPrototypeOf(b, a); b.w = 7; console.log(b.v, a.v, Object.keys(b)); b.v = 8; console.log(b.v, a.v); delete b.v; console.log(b.v);
