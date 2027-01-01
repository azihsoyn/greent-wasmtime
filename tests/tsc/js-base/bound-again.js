class B { constructor() { this.h = this.h.bind(this); this.on = []; } h() { return this.on.length; } } var b = new B(); var f = b.h; console.log(f());
