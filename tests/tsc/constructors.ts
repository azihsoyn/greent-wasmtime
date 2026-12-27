// Classes as values, with the types `new (...) => T` and `typeof C`.
class Base {
  static made = 0;
  id: number;
  constructor(id: number = 1) {
    this.id = id;
    Base.made++;
  }
  show(): string {
    return "base " + this.id;
  }
}
class Sub extends Base {
  show(): string {
    return "sub " + this.id;
  }
}
class Named {
  constructor(public name: string, private n: number) {}
  text(): string {
    return this.name + this.n;
  }
}

function make<T>(c: new () => T): T {
  return new c();
}
console.log(make(Base).show(), make(Sub).show(), make(Sub).id, Base.made);
const makers: (new (id: number) => Base)[] = [Base, Sub];
for (const m of makers) console.log(new m(7).show(), m.name);

type Ctor<T, A extends unknown[] = []> = new (...args: A) => T;
function build<T>(c: Ctor<T, [string, number]>, name: string): T {
  return new c(name, 2);
}
console.log(build(Named, "ann").text());

interface Factory {
  new (id: number): Base;
}
const table: Record<string, Factory> = { base: Base, sub: Sub };
console.log(new table["sub"](3).show());

function same(c: typeof Base): boolean {
  return c === Base;
}
console.log(same(Base), same(Sub));

class Registry {
  private known = new Map<string, new () => Base>();
  add(name: string, c: new () => Base): this {
    this.known.set(name, c);
    return this;
  }
  get(name: string): Base {
    const c = this.known.get(name);
    if (c === undefined) throw new Error("no " + name);
    return new c();
  }
}
const r = new Registry().add("a", Base).add("b", Sub);
console.log(r.get("b").show(), r.get("a") instanceof Sub);
const byClass = new Map<new () => Base, string>([[Base, "first"], [Sub, "second"]]);
console.log(byClass.get(Sub));
console.log(Base, Sub);
function isA(x: unknown, c: new () => Base): boolean {
  return x instanceof c;
}
console.log(isA(new Sub(), Base), isA(new Base(), Sub), isA(1, Base));
const pick = (big: boolean): typeof Base => (big ? Sub : Base);
console.log(new (pick(true))(9).show());

interface Compare {
  (a: number, b: number): number;
}
const down: Compare = (a, b) => b - a;
console.log([1, 3, 2].sort(down));
