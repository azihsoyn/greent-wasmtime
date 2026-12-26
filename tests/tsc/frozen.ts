const o = Object.freeze({ a: 1, b: "x" });
const plain = { a: 1 };
console.log(o.a + 1, o.b.length, Object.isFrozen(o), Object.isFrozen(plain), Object.isSealed(o), Object.isExtensible(plain));
const xs: readonly number[] = Object.freeze([1, 2, 3]);
console.log(xs.length, Object.isFrozen(xs), Object.isFrozen(3));
