class E { constructor() { for (const k of ["emit"]) { const f = this[k]; this[k] = (...a) => f.apply(this, a); } } emit(...r) { return r.length; } } console.log(new E().emit(1, 2, 3));
