// Properties that are stored in objects whose classes do not have them.
class A { constructor() { this.a = 1; } }
class B { constructor() { this.b = 1; } }
class Marker {
  finish(node) {
    if (this.range) node.range = [1, 2];
    if (this.loc) node.loc = { line: 1 };
    return node;
  }
  parse(x) { return x ? this.finish(new A()) : this.finish(new B()); }
}
const m = new Marker();
console.log(m.parse(1), Object.keys(m.parse(0)));
m.range = m.loc = true;
const both = [m.parse(0), m.parse(1)];
console.log(both, both[0].range, "range" in both[1], JSON.stringify(both));

const kept = new Map([["k", new A()]]);
kept.get("k").tag = 5;
console.log(kept, "tag" in new A());

class Base { constructor() { this.x = 1; } }
class Below extends Base {}
function mark(o, k) { o.mark = k; return o; }
console.log(mark(new Below(), 1), mark(new Base(), "s"), new Base().mark, mark(new B(), 3).mark);

function make(message) {
  let error = new Error(message);
  try { throw error; } catch (base) { error = Object.create(base); }
  return error;
}
const e = make("Line 1");
e.index = 4;
console.log(e.message, e.index);
