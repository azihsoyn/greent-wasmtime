class A { constructor() { this.on = new Map(); } add(f) { this.on.set(f, 1); return this.on.size; } m() {} } var a = new A(); a.add(a.m); console.log(a.add(a.m), a.add(new A().m), a.on.has(a.m));
