class A { constructor() { this.p = 1; } } const b = new A(); console.log("late" in b); b.late = true; console.log(b, "late" in b);
