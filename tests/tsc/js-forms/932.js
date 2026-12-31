class Q { constructor() { this.a = 1; } } function g(q) { Object.defineProperty(q, "b", { get() { return this.a + 1; }, enumerable: false }); } const q = new Q(); g(q); console.log(q.b, q);
