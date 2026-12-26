class Box<T> { v: T; constructor(v: T) { this.v = v; } get(): T { return this.v; } map<U>(f: (x: T) => U): Box<U> { return new Box(f(this.v)); } }
const show = (b: Box<any>) => String(b.get()) + b.v; const bs: Box<any>[] = [new Box(1), new Box("a")]; console.log(show(new Box(2)), bs.map(show), bs.length);
const m = new Map<string, Box<any>>([["x", new Box(true)]]); console.log(m.get("x")?.v, m.get("x")!.get(), m.get("x") instanceof Box); const one = bs[1] as Box<string>; console.log(one.v.toUpperCase());
