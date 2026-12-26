// A file that webpack made, errors that inherit from errors, and values of
// the language that have no properties of their own.
const b = require("./bundle");
const s = new b.Square(3);
console.log(s.name, s.area(), b.count(), s instanceof b.Square);

function make(message, column) {
  let error = new Error(message);
  try {
    throw error;
  } catch (base) {
    if (Object.create && Object.defineProperty) {
      error = Object.create(base);
      Object.defineProperty(error, "column", { value: column });
    }
  }
  return error;
}
const e = make("Line 1", 7);
console.log(e.message, e.column, e instanceof Error, String(e));

console.log(JSON.stringify({ r: /x/g, p: Promise.resolve(1), w: new WeakMap(), m: new Map([[1, 2]]), b: new ArrayBuffer(2) }));
console.log(Object.keys(/x/), Object.keys(Promise.resolve(1)), { .../y/g }, JSON.stringify([1].values()));
class Named extends RegExp { constructor() { super("x"); this.k = 1; } }
console.log(JSON.stringify(new Named()), Object.keys(new Named()));
