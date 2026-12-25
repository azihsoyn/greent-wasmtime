// Functions that replace themselves, and functions used before their variable
// has a value.
function assign() {
  assign = Object.assign ? Object.assign.bind() : function (to) { return to; };
  return assign.apply(this, arguments);
}
console.log(assign({}, { a: 1 }, { b: 2 }), assign({ c: 3 }, { d: 4 }));

function cache() {
  var made = new Map();
  cache = function () { return made; };
  return made;
}
cache().set("a", 1);
console.log(cache().size, cache() === cache());

function outer() {
  function step(n) {
    if (n > 2) step = function () { return "late"; };
    return n;
  }
  return [step(1), step(3), step(4)];
}
console.log(outer(), outer());

let twice = (n) => add(n, n);
let add = (a, b) => a + b;
console.log(twice(4));

function edit(text) {
  var rule = {
    replace: function replace(from, to) { text = text.replace(from, to); return rule; },
    get: function get() { return text; },
  };
  return rule;
}
console.log(edit("a|b").replace("a", "c").replace("b", "d").get());

class Clock {
  constructor() { this.now = 7; this.reads = 0; }
  start() {
    const left = (end) => end - now();
    const same = (x) => x === first;
    const now = () => { this.reads++; return this.now; };
    const first = { at: now() };
    return [left(10), same(first), same({ at: 7 }), this.reads];
  }
}
console.log(new Clock().start());

const timer = (done) => { const t = setTimeout(() => { clearTimeout(t); done(); }, 1); };
timer(() => console.log("timer"));
