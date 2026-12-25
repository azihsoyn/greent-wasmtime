// A `var` in a function hides one outside with the same name.
function plain(): number[] {
  var x = 1;
  const f = function (): number { var x = 5; x++; return x; };
  return [f(), x];
}
function other(): string {
  var o = [1, 2];
  const f = (): string => { var o = { y: 5 }; return "y" + o.y; };
  return f() + o.length;
}
function loops(): number[] {
  var out: number[] = [];
  for (var i = 0; i < 3; i++) {
    (function () { for (var i = 10; i < 12; i++) out.push(i); })();
  }
  out.push(i);
  return out;
}
function blocks(): number[] {
  var x = 1;
  const f = (): number => { { var x = 2; } const g = () => ++x; g(); return x; };
  return [f(), x];
}
function caught(): string {
  var e = "out";
  const f = (): string => { try { throw new Error("in"); } catch (e) { return (e as Error).message; } };
  return f() + e;
}
function shared(): number {
  var x = 1;
  const f = (): void => { x += 5; };
  f();
  return x;
}
var x = 7;
const g = (): number => { var x = 2; x++; return x; };
console.log(plain(), other(), loops(), blocks(), caught(), shared(), g(), x);
