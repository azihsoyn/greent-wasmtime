const isP = (o) => typeof o === "object" && o && o.constructor === Object && !(  "x" in Object.prototype);
const a = {}; const c = Object.create(a); c.x = 1; console.log(isP(a), isP(c), c.constructor === Object, isP(Object.create(c)), "x" in Object.create(c), Object.create(null).constructor);
function F() {} new F();
