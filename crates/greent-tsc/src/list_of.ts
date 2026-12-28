
// --- What `class L<T> extends Array<T>` extends in TypeScript (`lists.rs`).
// Members that the class does not have are those of the array `__l`, which
// stays the same one, so it is also what is given where an array is expected.
class __ListOf<T> extends __Iterable<T> {
  __l: T[];
  constructor(...xs: T[]) {
    super();
    const n: unknown = xs.length === 1 ? xs[0] : undefined;
    if (typeof n === "number") {
      if (n < 0 || n > 4294967295 || n % 1 !== 0) throw new RangeError("Invalid array length");
      if (n > 0) throw new TypeError("a class that extends Array cannot begin with holes yet");
      this.__l = [];
    } else this.__l = xs;
  }
  __items(): unknown { return this.__l; }
  toJSON(): unknown { return this.__l; }
  toString(): string { return this.__l.join(); }
  [Symbol.iterator](): __Iterator<T> { return new __ArrayValues<T>(this.__l); }
}
// A test in the function itself would make an array of `x` there.
function __isListed(x: unknown): boolean { return Array.isArray(x); }
