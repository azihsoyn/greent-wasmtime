function fibi(n: number): number {
  let a = 0;
  let b = 1;
  for (let i = 0; i < n; i++) {
    const t = a + b;
    a = b;
    b = t;
  }
  return a;
}
function neg(x: number): number { return -x; }
function mul(a: number, b: number): number { return a * b; }
function div(a: number, b: number): number { return a / b; }
function rem(a: number, b: number): number { return a % b; }
function half(n: number): number {
  let x = 0;
  for (let i = 0; i < n; i++) x += 0.5;
  return x;
}
function big(): number { return 2147483647 + 1; }
function lit(): number { return 3000000000 - 1; }
function g(k: number): number {
  if (k > 2147483640) return 0;
  return k + 10;
}
function g2(k: number): number {
  if (k < 5) {
    k = 2147483647;
    return k + 1;
  }
  return k;
}
function g3(k: number): number { return k >= 2147483600 ? k - 1 : k + 47; }
function sq(x: number): number { return x * x; }
function both(a: number, b: number): boolean { return a < b && sq(a) < 100; }
function cnt(n: number): number {
  let c = 0;
  while (c < n) c++;
  return c;
}
function dec(n: number): number {
  let c = n;
  c--;
  c -= 3;
  c *= 2;
  return c;
}
let state = 0;
function bump(): number { state = state + 1; return state; }
function readState(): number { return state * 2; }
console.log("fibi", fibi(10), fibi(46), fibi(47), fibi(80));
console.log("neg", neg(5), 1 / neg(0), neg(-2147483648), neg(1.5));
console.log("mul", mul(6, 7), 1 / mul(-3, 0), 1 / mul(0, 5), mul(65536, 65536), mul(1.5, 2));
console.log("div", div(7, 2), div(6, 3), div(1, 0));
console.log("rem", rem(7, 3), 1 / rem(-4, 2), rem(7, 0), rem(-7, 3));
console.log("half", half(3), "big", big(), lit());
console.log("g", g(2147483647), g(2147483630), g(-5), g2(1), g2(9), g3(2147483647), g3(2147483599));
console.log("sq", sq(46341), sq(-3), both(3, 4), both(11, 12), both(5, 1));
console.log("cnt", cnt(5), cnt(2.5), cnt(-1), dec(10), dec(-2147483648));
console.log("state", bump(), bump(), readState());
console.log("rem2", rem(5, Infinity), rem(-5, Infinity), 1 / rem(-0, 3), rem(5.5, 2), rem(-5.5, 2), rem(Infinity, 2), rem(1e17, 3));
console.log("rem3", rem(0.3, 0.1) === 0.09999999999999998, rem(5.5, 0.1) === 5.5 % 0.1, rem(1e300, 7e-300) === 1e300 % 7e-300, rem(-1e20, 7) === -1e20 % 7, rem(1e-310, 3e-311) === 1e-310 % 3e-311, rem(7, 5e-324) === 0);
