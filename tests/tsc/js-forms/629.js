class M extends Error { constructor(k) { super("Missing " + k, k); this.key = k; } } console.log(new M("x").message, new M("y").cause);
