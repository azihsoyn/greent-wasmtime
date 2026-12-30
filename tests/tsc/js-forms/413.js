class T { constructor() { this.a = 1; } } const p = Object.assign(new T(), { substring(a, b) { return "hello".slice(a, b); }, get() { return this.substring(0, this.a); } }); console.log(p.get());
