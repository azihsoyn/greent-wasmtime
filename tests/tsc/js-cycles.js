// Files that require each other, and files that a function requires.
const A = require("./js-cycles/a");
const a = new A();
console.log(a.hi(), a.isA(), a.mk().who(), a.mk().isA());
function later() {
  const L = require("./js-cycles/l");
  const l = new L(4);
  return [l.twice(), l.n, l.more(), l instanceof L];
}
console.log(later(), later());
function cycle() {
  const Q = require("./js-cycles/q");
  const q = new Q();
  return [q.z(), q.q().z()];
}
console.log(cycle());
function global() {
  return require("./js-cycles/c2").w2;
}
console.log(global(), typeof { g: globalThis }.g);
