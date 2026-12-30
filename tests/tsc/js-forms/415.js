class T { constructor() { this.a = 1; } } const p = Object.assign(new T(), { map(f) { return f(this.a); }, get() { return this.map((x) => x + 1); } }); console.log(p.get());
