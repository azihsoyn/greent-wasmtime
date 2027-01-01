class A { constructor() { this.length = 1; this[0] = "x"; } get [Symbol.isConcatSpreadable]() { return true; } } console.log([1].concat(new A()));
