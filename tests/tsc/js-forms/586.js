class A { constructor() { this.v = z; } } try { new A(); } catch (e) { console.log(e.message); } const z = 3; console.log(new A().v);
