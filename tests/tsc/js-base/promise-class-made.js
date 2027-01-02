class B extends Promise { constructor(f) { super(f); console.log("made"); } }
const b = new B((r) => r(1)); const c = b.then((x) => x); console.log(c instanceof B, c.constructor.name); const d = B.resolve(3); console.log(d instanceof B, B.reject(1).catch(() => 1) instanceof B, B.all([b]) instanceof B, b.finally(() => 1) instanceof B); 
