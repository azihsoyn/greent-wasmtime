// Classes in functions that use the functions' variables and type parameters.
function parse(src: string) {
  let i = 0;
  abstract class Node {
    abstract ev(): number;
  }
  class Num extends Node {
    n: number;
    constructor(n: number) {
      super();
      this.n = n;
    }
    ev() {
      return this.n * scale;
    }
  }
  class Bin extends Node {
    op: string;
    l: Node;
    r: Node;
    constructor(op: string, l: Node, r: Node) {
      super();
      this.op = op;
      this.l = l;
      this.r = r;
    }
    ev() {
      const a = this.l.ev(), b = this.r.ev();
      return this.op === "+" ? a + b : a * b;
    }
  }
  const scale = 1;
  const atom = (): Node => new Num(Number(src[i++]));
  const mul = (): Node => {
    let l = atom();
    while (src[i] === "*") {
      i++;
      l = new Bin("*", l, atom());
    }
    return l;
  };
  let l = mul();
  while (src[i] === "+") {
    i++;
    l = new Bin("+", l, mul());
  }
  return l.ev();
}
console.log(parse("1+2*3+4"));

function createStore<S extends object>(init: S) {
  let state = init;
  const subs = new Set<(s: S) => void>();
  class Store {
    get value() {
      return state;
    }
    set(p: Partial<S>) {
      state = { ...state, ...p };
      subs.forEach((f) => f(state));
    }
    sub(f: (s: S) => void) {
      subs.add(f);
      return () => subs.delete(f);
    }
  }
  return new Store();
}
const s = createStore({ a: 1, b: "x" });
const off = s.sub((v) => console.log("got", v));
s.set({ a: 2 });
off();
s.set({ b: "y" });
console.log(s.value, createStore({ n: [1] }).value);

function list<T>() {
  class Cell {
    next: Cell | null = null;
    v: T;
    constructor(v: T) {
      this.v = v;
    }
  }
  interface List {
    add(v: T): void;
    all(): T[];
  }
  let head: Cell | null = null;
  const l: List = {
    add(v) {
      const c = new Cell(v);
      c.next = head;
      head = c;
    },
    all() {
      const out: T[] = [];
      for (let c = head; c; c = c.next) out.push(c.v);
      return out;
    },
  };
  return l;
}
const words = list<string>(), nums = list<number>();
words.add("a");
words.add("b");
nums.add(1);
console.log(words.all(), nums.all());

// Fields whose values use the variables, and variables without a value.
function counter(step: number, name = "c") {
  let next: number;
  let last: string | undefined;
  next = 1;
  class Id {
    id = next * step;
    tags = [name];
    #at = step;
    constructor() {
      next++;
      last = `${name}${this.id}`;
    }
    at() {
      return this.#at + this.id;
    }
  }
  const before = last;
  const ids = [new Id(), new Id()];
  return [before, last, next, ids.map((i) => i.at()), ids[1]!.tags];
}
console.log(counter(3), counter(1, "d"));

// Parents inside and outside of the function, and errors.
class Base {
  n: number;
  constructor(n: number, extra = 1) {
    this.n = n + extra;
  }
}
function check(limit: number) {
  class TooMany extends Error {
    constructor(n: number) {
      super(`${n} > ${limit}`);
      this.name = "TooMany";
    }
  }
  class Plain extends Error {
    over() {
      return limit;
    }
  }
  class A extends Base {
    label() {
      return `${this.n}/${limit}`;
    }
  }
  class B extends A {
    label() {
      return super.label() + "!" + limit;
    }
  }
  const out = [new A(1).label(), new B(2, 5).label()];
  try {
    throw new TooMany(9);
  } catch (e) {
    if (e instanceof TooMany) out.push(`${e.name}: ${e.message}`);
  }
  const p = new Plain("plain");
  out.push(p.message + p.over());
  return out;
}
console.log(check(4));

// A test tells more of a variable for one class than for another.
function size(x: number | string) {
  if (typeof x === "string") {
    class Text {
      len() {
        return x.length;
      }
    }
    return new Text().len();
  }
  class Num {
    dbl() {
      return x * 2;
    }
  }
  return new Num().dbl();
}
console.log(size("abc"), size(4));

for (const name of ["a", "b"]) {
  class T {
    hi() {
      return name;
    }
  }
  console.log(new T().hi());
}

async function run(names: string[], p: Promise<number>) {
  const log: string[] = [];
  class Job {
    n: string;
    constructor(n: string) {
      this.n = n;
    }
    async go() {
      log.push("start " + this.n);
      log.push(`end ${this.n} ${(await p) + 1}`);
    }
  }
  await Promise.all(names.map((n) => new Job(n).go()));
  return log;
}
console.log(await run(["a", "b"], Promise.resolve(3)));

function outer(a: number) {
  function inner(b: number) {
    class A {
      static of(c: number) {
        return new A(c);
      }
      c: number;
      constructor(c: number) {
        this.c = c;
      }
      v() {
        class Deep {
          w() {
            return a * 100 + b;
          }
        }
        return new Deep().w() + this.c;
      }
    }
    return A.of(1).v();
  }
  return inner(1) + inner(2);
}
console.log(outer(3));
export {};
