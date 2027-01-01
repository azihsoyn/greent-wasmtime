function F() {} new F(); const e = new RangeError("m"); e.code = 3;
console.log(Object.getOwnPropertyNames(e), Object.getOwnPropertyNames(new Error()), Object.getOwnPropertyNames(new Error("a", { cause: 1 })));
const p = Object.getPrototypeOf(e);
console.log(Object.getOwnPropertyNames(p));
console.log(Object.getOwnPropertyNames(Object.getPrototypeOf(p)));
console.log(p === RangeError.prototype, p.name, p.message === "", Object.getPrototypeOf(p).name, e["name"], e["message"], typeof e["stack"]);
class A extends Error { constructor(m) { super(m); this.z = 1; } } console.log(Object.getOwnPropertyNames(new A("q")), Object.keys(new A("q")), Object.hasOwn(e, "message"), Object.hasOwn(new Error(), "message"), e.hasOwnProperty("stack"));
