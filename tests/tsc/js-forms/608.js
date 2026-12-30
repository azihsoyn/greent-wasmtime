class B { static make() { return new B(d); } constructor(x) { this.x = x; } } try { B.make(); } catch (e) { console.log(e.message); } const d = 1; console.log(B.make());
