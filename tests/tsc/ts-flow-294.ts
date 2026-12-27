// Functions that hand on `this`, and types inferred from rest parameters.
let log: string[] = [];
const timed = <A extends readonly unknown[], R>(name: string, f: (...a: A) => R) =>
  function (this: unknown, ...a: A): R {
    log.push(name + a.length);
    return f.apply(this, a);
  };
const add = timed("add", (a: number, b: number) => a + b);
console.log(add(1, 2), log);

function later(f: (n: number) => void) {
  return function (this: any, n: number) {
    const run = () => f.call(this, n + 1);
    run();
  };
}
later(n => console.log("got", n))(3);

const curry = <A, B, C>(f: (a: A, b: B) => C) => (a: A) => (b: B) => f(a, b);
const sum = (...a: readonly number[]) => a.reduce((x, y) => x + y, 0);
const joined = (s: string, ...rest: string[]) => s + rest.join("-");
console.log([1, 2].map(curry(sum)(1)), curry(joined)("a")("b"));
const three = <A, B, C, D>(f: (a: A, b: B, c: C) => D, a: A, b: B, c: C) => f(a, b, c);
console.log(three((n: number, ...s: string[]) => n + s.join(), 1, "a", "b"));
const spread = <A extends unknown[], R>(f: (...a: A) => R, ...a: A) => f(...a);
console.log(spread((...x: number[]) => x.length, 1, 2, 3));
