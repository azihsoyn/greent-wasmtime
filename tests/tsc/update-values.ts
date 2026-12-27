// What `x++` gives is what `x` was, also when adding and subtracting 1 loses it.
class Box {
  static #total = 0.1;
  #n = 0.1;
  get n(): number { return this.#n; }
  set n(v: number) { this.#n = v; }
  static get total(): number { return Box.#total; }
  static set total(v: number) { Box.#total = v; }
}
const b = new Box();
console.log(b.n++, b.n, b.n--, b.n, ++b.n);
console.log(Box.total++, Box.total, Box.total--, Box.total);
let u: any = 0.1;
console.log(u++, u);
u = JSON.parse("\"0.3\"");
console.log(u--, u);
const o: any = { a: 2 ** 53, b: -0 };
console.log(o.a++, o.a, o.b++, o.b);
const l: any[] = [0.7];
console.log(l[0]++, l[0]);
console.log([1, 2, 1, 2].lastIndexOf(2, 2), [1, 2, 1, 2].lastIndexOf(1, -3), "a\ud800".isWellFormed(), " a".trimLeft());
