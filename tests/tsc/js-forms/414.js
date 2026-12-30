class T { constructor() { this.a = 1; } } const p = Object.assign(new T(), { substring(a, b) { return "hello".slice(a, b); } }); console.log(p.substring(0, 2));
