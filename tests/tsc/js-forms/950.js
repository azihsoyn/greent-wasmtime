const f = (m) => class { constructor(a) { this.a = a; } hi() { return m + this.a; } static make(a) { return new this(a).hi(); } }; const C = f("*"); console.log(C.make("x"));
