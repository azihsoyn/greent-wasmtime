// A class in a function that only stores in the function's variables.
function f(k) {
  let c = 0;
  let d = 0;
  class A {
    set() {
      c = 1;
      [d] = [k];
    }
    add() {
      c += k;
    }
  }
  const a = new A();
  a.set();
  a.add();
  return [c, d];
}
console.log(f(2), f(5));
