function F() {} new F();
const N = [Array, Object, Map, Date, String, Number, Function, Error, RegExp, Promise, Set, Boolean];
const X = [[], {}, new Map(), new Date(0), "", 1, () => 1, new Error("x"), /a/, Promise.resolve(1), new Set(), true];
console.log(N.map((c, i) => X[i].constructor === c).join());
console.log(N.map((c) => c.name).join(), N.map((c) => c.prototype.constructor === c).join());
