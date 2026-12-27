// A property that is a field of one class and a getter of another.
class A { x = 1; }
class B { get x() { return "b"; } }
class C { x: number | null = null; }
const show = (v: A | B | C) => v.x;
for (const v of [new A(), new B(), new C()]) console.log(show(v));

class Up { n = 0; get twice() { return ++this.n * 2; } }
class Fixed { twice = 5; }
const all: (Up | Fixed)[] = [new Up(), new Fixed()];
let sum = 0;
for (const v of all) {
  sum += v.twice;
  if (v.twice > 3) sum += v.twice;
}
console.log(sum, all[0]!.twice, all[1]!.twice);

interface Named { readonly label: string }
class Tag implements Named { constructor(label: string) { this.label = label; } readonly label: string; }
class Pair implements Named { left = "l"; right = "r"; get label() { return `${this.left}-${this.right}`; } }
const labels = (xs: (Tag | Pair)[]) => xs.map(x => x.label.toUpperCase());
console.log(labels([new Tag("t"), new Pair()]));

class E1 { m(x: number) { return x; } }
class E2 { m(x: number) { return String(x); } }
const call = (v: E1 | E2, n?: number) => {
  if (n === undefined) return 0;
  const r = v.m(n);
  return typeof r === "string" ? r + "!" : r + n;
};
console.log(call(new E1(), 2), call(new E2(), 3), call(new E1()));
