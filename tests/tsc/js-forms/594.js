"use strict"; class C { constructor() { this.a = 1; Object.freeze(this); } set(v) { this.a = v; } } const c = new C(); try { c.set(2); } catch (e) { console.log(e.message); } console.log(c.a);
