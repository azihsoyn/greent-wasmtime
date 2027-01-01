class Q { constructor(a, b) { this[0] = a; this[1] = b; } sum() { return this[0] + this[1]; } } const q = new Q(1, 2); console.log(q.sum(), Object.keys(q), 1 in q);
