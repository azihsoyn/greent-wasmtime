// `var` is one variable for the whole function, wherever it is declared.
const fs: (() => number)[] = [];
for (let i = 0; i < 3; i++) { var x = i; fs.push(() => x); }
console.log(fs[0](), fs[2](), x);
for (var i = 0; i < 3; i++) {}
console.log(i);
for (var i = 5; i < 7; i++) {}
console.log(i);
function f(p: number, on: boolean): number {
  if (on) { var a = p * 2; } else { var a = 0.5; }
  for (var k = 0; k < 4; k++) { var last = k; }
  var p = p + 1;
  { var p = p + 1; }
  for (var v of [7, 8]) {}
  for (var v of [9]) {}
  return a + k * 10 + last * 100 + p * 1000 + v * 10000;
}
console.log(f(1, true), f(1, false));
// Without a value, a `var` keeps the one it has.
function keep(): number {
  let sum = 0;
  for (let n = 0; n < 4; n++) {
    var kept: number;
    if (n === 0) kept = 5; else kept += n;
    sum += kept;
  }
  return sum + kept;
}
console.log(keep());
function captured(): string {
  const gs: (() => number)[] = [];
  for (let n = 0; n < 3; n++) { var c: number; if (n === 0) c = 10; c += n; gs.push(() => c++); }
  return `${gs[0]()} ${gs[2]()} ${c}`;
}
console.log(captured());
// A `let` in a block hides it.
var out = 1;
{ let out = 2; out++; console.log(out); }
if (out === 1) { var out = 3; }
console.log(out);
// Past int32.
function big(): number { for (var n = 2147483646; n < 2147483649; n++) {} return n; }
console.log(big());
