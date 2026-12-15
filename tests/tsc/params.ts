// Number parameters of methods and constructors: i32s while every call
// passes int32s and the body keeps them int32s.

class Box {
  id: number;
  size: number;
  constructor(id: number, size: number) {
    this.id = id;
    this.size = size;
  }
  // Called with int32s only; the sum leaves int32.
  add(a: number, b: number): number {
    return a + b;
  }
  // One call passes a non-integer.
  scale(k: number): number {
    return this.size * k;
  }
  // The body assigns a non-integer to the parameter.
  halve(n: number): number {
    n = n / 2;
    return n;
  }
  // `++` past int32.
  next(n: number): number {
    n++;
    return n;
  }
  neg(n: number): number {
    return -n;
  }
}

class Base {
  tag: number;
  constructor(tag: number) {
    this.tag = tag;
  }
  pick(i: number): number {
    return i * 2;
  }
}

class Sub extends Base {
  constructor(tag: number) {
    super(tag);
  }
  pick(i: number): number {
    return i + 0.5;
  }
}

// No constructor of its own: `new Leaf(...)` runs Base's.
class Leaf extends Base {}

const b = new Box(3, 2.5);
console.log(b.id, b.size, b.add(2147483647, 1), b.add(1, 2));
console.log(b.scale(2), b.scale(0.5));
console.log(b.halve(5), b.next(2147483647), 1 / b.neg(0));
const s = new Sub(7);
const l = new Leaf(1.5);
const x: Base = s;
console.log(s.tag, l.tag, x.pick(3), new Base(4).pick(3), s.pick(2147483647));
