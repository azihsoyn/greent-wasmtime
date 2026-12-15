// Arrays that grow with push and shrink with pop, next to fixed ones.

class Node {
  id: number;
  constructor(id: number) {
    this.id = id;
  }
}

function sum(xs: number[]): number {
  let s = 0;
  for (let i = 0; i < xs.length; i++) {
    s += xs[i];
  }
  return s;
}

// Starts empty and grows past several backing arrays.
const xs: number[] = [];
for (let i = 0; i < 100; i++) {
  xs.push(i * 1.5);
}
console.log(xs.length);
console.log(sum(xs));
console.log(xs[0]);
console.log(xs[99]);

// push returns the new length; pop the last element.
const ys: number[] = [1, 2, 3];
console.log(ys.push(4));
console.log(ys.pop());
console.log(ys.pop());
console.log(ys.length);
ys[1] = 20;
console.log(ys[0] + ys[1]);
ys.push(7);
console.log(sum(ys));

// A stack of objects.
const stack: Node[] = [];
for (let i = 0; i < 10; i++) {
  stack.push(new Node(i));
}
let ids = 0;
while (stack.length > 0) {
  const n = stack.pop()!;
  ids = ids * 10 + n.id;
}
console.log(ids);
console.log(stack.length);

// Arrays of a type that never grows stay plain arrays.
const fixed: boolean[] = [true, false, true];
let t = 0;
for (let i = 0; i < fixed.length; i++) {
  if (fixed[i]) {
    t++;
  }
}
console.log(t);
