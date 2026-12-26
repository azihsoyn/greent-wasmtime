class A { n = 1; constructor() { this.f = this.f.bind(this); this.g = this.g.bind(this); } f() { return this.n; } async g(x: number) { return x + this.n; } }
const a = new A(); const { f, g } = a; console.log(f(), f.name, g.name, a.f()); g(2).then((v) => console.log(v));
