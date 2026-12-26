// Narrowing at the top level, `new.target`, rest parameters that are passed
// on, fields of unions by name, and classes made for an interface.

let x: number | string = 5;
console.log(x + 1);
x = x > 3 ? "big" : "small";
console.log(x.length);

// A function that assigns the variable can run at any time.
let y: number | string = 1;
function change(): void { { let y = 2; y++; } y = "changed"; }
change();
console.log(typeof y === "string" ? y.length : y + 1);
// These assign variables of their own.
let z: number | string = 7;
function own(): number { let sum = 0; for (let z = 0; z < 3; z++) sum += z; { let z = 5; z++; sum += z; } return sum; }
class Own { n: number; constructor(z: number) { z++; this.n = z; } }
console.log(own(), new Own(1).n, z * 2);

interface MouseEvt { type: "mouse"; x: number }
interface KeyEvt { type: "key"; key: string }
type Evt = MouseEvt | KeyEvt;
type Of<T extends Evt["type"]> = Extract<Evt, { type: T }>;
const handlers: { [T in Evt["type"]]: (e: Of<T>) => string } = {
  mouse: (e) => "m" + e.x,
  key: (e) => "k" + e.key,
};
console.log(handlers.key({ type: "key", key: "q" }), handlers.mouse({ type: "mouse", x: 1 }));
const kind: Evt["type"] = "key";
console.log(kind);

type Fn<A extends any[], R> = (...a: A) => R;
function twice<A extends any[]>(f: Fn<A, void>): Fn<A, void> {
  return (...a) => { f(...a); f(...a); };
}
twice((n: number, s: string) => console.log(n + 1, s))(1, "a");
twice(() => console.log("none"))();

class NotFound extends Error {
  readonly code = 404;
  constructor(what: string) {
    super(`${what} not found`);
    this.name = new.target.name;
    Object.setPrototypeOf(this, new.target.prototype);
  }
}
class NoFile extends NotFound {
  constructor() { super("file"); Object.setPrototypeOf(this, NoFile.prototype); }
}
for (const make of [() => new NotFound("x"), () => new NoFile()]) {
  try {
    throw make();
  } catch (e) {
    if (e instanceof NotFound) console.log(e.name, e.code, `${e}`, e instanceof NoFile);
  }
}

interface Repo<T extends { id: number }> {
  find(id: number): T | undefined;
  save(x: T): void;
  all(): readonly T[];
}
class Memory<T extends { id: number }> implements Repo<T> {
  #items: T[] = [];
  find(id: number) { return this.#items.find((x) => x.id === id); }
  save(x: T) {
    const i = this.#items.findIndex((y) => y.id === x.id);
    if (i >= 0) this.#items[i] = x;
    else this.#items.push(x);
  }
  all() { return this.#items; }
}
const repo: Repo<{ id: number; name: string }> = new Memory();
repo.save({ id: 1, name: "a" });
repo.save({ id: 1, name: "b" });
repo.save({ id: 2, name: "c" });
console.log(repo.all(), repo.find(3), repo.find(2)?.name);

function has(o: { [k: string]: number }, k: PropertyKey): boolean { return k in o; }
console.log(has({ a: 1 }, "a"), has({ a: 1 }, 1));
