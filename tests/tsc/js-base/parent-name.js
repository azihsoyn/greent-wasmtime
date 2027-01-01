// The name of a class that extends one given to a function.
function make(P) { class D extends P {} return () => new D(); } const M = make(Error); const a = M(); const p = Object.getPrototypeOf(a); const c = p.constructor; console.log(p.constructor.name, c.name, c === Error, c === a.constructor, a.constructor.name, Object.getOwnPropertyNames(p));
