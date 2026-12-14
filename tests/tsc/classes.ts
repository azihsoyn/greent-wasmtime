// Classes, null, arrays and bitwise operators.

const FLAG = 4;
const MASK = ~FLAG;
const MIXED = (FLAG << 3) | 1;

class Shape {
  sides: number = 0;
  name: number;

  constructor(name: number) {
    this.name = name;
  }

  area(): number {
    return 0;
  }

  describe(): number {
    return this.name * 1000 + this.area();
  }
}

class Square extends Shape {
  side: number;

  constructor(side: number) {
    super(2);
    this.sides = 4;
    this.side = side;
  }

  area(): number {
    return this.side * this.side;
  }
}

class Rect extends Shape {
  w: number;
  h: number = 1;

  constructor(w: number, h: number) {
    super(3);
    this.w = w;
    this.h = this.h * h;
  }

  area(): number {
    return this.w * this.h;
  }
}

// No constructor: inherits Rect's.
class Box extends Rect {
  depth: number = 7;
}

abstract class Node2 {
  next: Node2 | null = null;
  abstract value(): number;
}

class Leaf extends Node2 {
  v: number;
  constructor(v: number) {
    super();
    this.v = v;
  }
  value(): number {
    return this.v;
  }
}

function total(list: Node2 | null): number {
  let sum = 0;
  let n = list;
  while (n != null) {
    sum += n.value();
    n = n.next;
  }
  return sum;
}

const shapes: Shape[] = [new Square(3), new Rect(2, 5), new Shape(1), new Box(4, 2)];
for (let i = 0; i < shapes.length; i++) {
  console.log("shape", shapes[i].describe(), shapes[i].sides);
}
const b = new Box(1, 1);
console.log("box", b.depth, b.h, b.area());

let list: Node2 | null = null;
for (let i = 1; i <= 4; i++) {
  const l = new Leaf(i * 10);
  l.next = list;
  list = l;
}
console.log("total", total(list), total(null));
console.log("null", list == null, list != null, null == list);

const sq = new Square(2);
const same: Shape = sq;
console.log("identity", same === sq, same === shapes[0]);

// Fields: compound assignment and postfix/prefix updates as values.
const r = new Rect(1, 1);
r.w += 5;
r.w *= 2;
console.log("w", r.w, r.w++, r.w, ++r.w, r.w--, r.w);
const xs = [1, 2, 3];
xs[1] += 40;
console.log("xs", xs[0], xs[1], xs[2], xs.length, xs[2]++, xs[2]);

// Bitwise operators with JS's ToInt32.
let big = 4294967296 + 5;
console.log("bits", big | 0, -1 >>> 0, -1 >>> 28, 1 << 31, 3.7 | 0, -3.7 | 0);
console.log("bits2", MASK, MIXED, ~0.5, ~-1, 2147483648 | 0, NaN | 0, Infinity | 0, -2147483649 | 0);
let state = 2;
state = state | FLAG;
console.log("state", state, (state & FLAG) != 0, state & MASK, (state ^ 0xd008) >> 1);
console.log("round", Math.round(2.5), Math.round(-2.5), Math.round(0.49999999999999994), Math.round(-0.4) === 0);
