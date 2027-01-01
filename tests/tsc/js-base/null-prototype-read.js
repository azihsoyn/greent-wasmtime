// The prototype of `Object.create(null)` as a prototype.
function T() {} T.prototype = Object.create(null); const p = T.prototype; console.log(Object.getPrototypeOf(p) === null); const t = new T(); console.log(Object.getPrototypeOf(t) === p, t.__proto__ === undefined, "toString" in t);
