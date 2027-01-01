// The text of an object below an error, in a program with a `valueOf`.
class V { valueOf() { return 7; } }
const e = Object.create(TypeError.prototype); e.message = "m";
console.log(new V() + 1, String(e), "" + e, e.toString(), e.name);
