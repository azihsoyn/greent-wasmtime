class P { hi() { return 1; } } const p = new P(); Object.defineProperty(Object.getPrototypeOf(p), "q", { get() { return this.hi(); } }); console.log(p.q);
