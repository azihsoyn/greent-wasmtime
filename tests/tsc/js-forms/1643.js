class C { constructor() { this.q = 1; } } const as = (t, ...a) => Object.assign(t, ...a); const c = new C(); const r = as(c, { q: 5 }); console.log(c.q, r === c, r);
