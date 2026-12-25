// Elements below 0, which are properties of the array.
const paths = [{ at: -1 }];
for (let k = -2; k <= 2; k += 2) paths[k] = { at: k };
console.log(paths[-2].at, paths[0].at, paths[2].at, paths[-1], paths.length);
paths[-2] = undefined;
console.log(paths[-2]);
const numbers = [1, 2];
for (let i = -1; i < 3; i++) numbers[i] = i * 10;
let sum = 0;
for (let i = -1; i < 3; i++) sum += numbers[i];
console.log(sum, numbers[-1], numbers[-5], numbers.length);

// Methods of what an assignment gives, as compilers write them.
function collect() {
  let range = [1];
  const add = (x) => { var _range; (_range = range).push.apply(_range, [x, 3]); };
  add(2);
  var _c;
  return (_c = range).concat.call(_c, [4]);
}
console.log(collect());

// What can be iterated.
class Steps { *[Symbol.iterator]() { yield 1; yield 2; } }
const has = (x) => Symbol.iterator in Object(x);
const reads = (x) => x[Symbol.iterator] != null;
for (const x of [[1], "ab", new Set([1]), new Map(), new Steps(), { a: 1 }, 5]) console.log(has(x), reads(x));
const list = (x) => { if (Symbol.iterator in Object(x)) return Array.from(x); throw new TypeError("no"); };
console.log(list(new Set([3, 4])), list("ab"), list(new Steps()));

// There is no compiler in the program, but a package can do without one.
let f;
try { f = new Function("a", "return a"); f(1); } catch (e) { f = (a) => a; }
console.log(f(3));
