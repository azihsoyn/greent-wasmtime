// Classes: initial order, overriding fields, static blocks, private methods.
const log: string[] = [];
class Base { kind = this.name(); constructor() { log.push("base:" + this.name()); } name() { return "base"; } static create() { return new this(); } }
class Derived extends Base { extra = log.push("field"); name() { return "derived"; } constructor() { super(); log.push("derived"); } }
const d = new Derived();
console.log(d.kind, log.join());
console.log(Derived.create().name(), Derived.create() instanceof Derived);
class Temp { static #count = 0; #c = 0; static { Temp.#count = 10; } get f() { return this.#c * 9 / 5 + 32; } set f(v: number) { this.#c = (v - 32) * 5 / 9; } #secret() { return ++Temp.#count; } tick() { return this.#secret(); } static is(o: object) { return #c in o; } }
const t = new Temp(); t.f = 212; console.log(t.f, t.tick(), t.tick(), Temp.is(t), Temp.is({}));
