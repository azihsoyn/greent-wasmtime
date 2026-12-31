const k = "zz"; const base = { inh: 1, hi() { return this.x + this.inh; } }; const o = { [k]: 1, __proto__: base, x: 2 }; console.log(o, o.hi(), Object.getPrototypeOf(o) === base);
