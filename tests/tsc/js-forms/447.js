class E { constructor() { for (const k of ["emit"]) this[k] = this[k].bind(this); } emit(a) { return a; } } console.log(new E().emit(1, 2, 3));
