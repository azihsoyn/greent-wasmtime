class Q { constructor() { this.a = 1; } } function g(q) { Object.defineProperty(q, "a", { get() { return 7; }, enumerable: true }); } const q = new Q(); g(q); console.log(q.a);
