// Classes that are values, and elements of one of several array types.
const e = new (class extends Error {
  code = 5;
  constructor() { super("boom"); this.name = "Boom"; }
})();
console.log(e.name, e.message, e.code, e instanceof Error);

abstract class Command {
  static readonly all: Command[] = [];
  readonly name: string;
  protected constructor(name: string) { this.name = name; Command.all.push(this); }
  abstract run(...a: string[]): string;
}
new (class Echo extends Command {
  constructor() { super("echo"); }
  run(...a: string[]) { return a.join(" "); }
})();
new (class extends Command {
  constructor() { super("count"); }
  run(...a: string[]) { return String(a.length); }
})();
console.log(Command.all.map(c => c.run("a", c.name)), Command.all[0]!.constructor.name);

interface Shape { area(): number }
const shapes: Shape[] = [new (class implements Shape { area() { return 1; } })(), new (class implements Shape { area() { return 2; } })()];
console.log(shapes.map(s => s.area()));
const Point = class Inner { x = 1; };
console.log(new Point().x, new Point());

const at = (x: number[] | string[], i: number) => x[i];
console.log(at([1, 2], 1), at(["a"], 0));
const zip = <T extends readonly unknown[][]>(...a: T) => a[0]!.map((_, i) => a.map(x => x[i]));
console.log(zip([1, 2], ["a", "b"]));
const last = (x: number[] | string[] | boolean[]) => x[x.length - 1] ?? "empty";
console.log(last([1, 2]), last([]), last([true]));
