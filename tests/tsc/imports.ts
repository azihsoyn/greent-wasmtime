// Programs in several files: imports/*.ts.
import first, { count, bump, limit as max, Box } from "./imports/counter.ts";
import * as geo from "./imports/shapes/index.ts";
import type { Shape } from "./imports/shapes/index.ts";
import { even, odd } from "./imports/even.ts";
import { Failure, attempt } from "./imports/errors.ts";
import { label as counterLabel } from "./imports/counter.ts";
import "./imports/effect.ts";
import { pick } from "./imports/pick.ts";

console.log("main starts");
// The same names mean other things here.
let total = 5;
function step(): number { return total; }
const label = "main";
console.log(first, count, max, total, step(), label, counterLabel);
// An import sees the exporting file's later writes.
bump(2);
bump(0.5);
console.log(count, total);
// Locals that hide imports, and a local with the name of another file's variable.
function hides(count: number): number {
  const max = count + 1;
  const hidden = 100;
  return max + hidden;
}
console.log(hides(1), count, max);
const later = (): number => count;
bump(1);
console.log(later());
// Generic and plain classes, and types.
const b = new Box<number>(7);
const s: Box<string> = new Box("in a box");
console.log(b.get(), s.get(), b.count);
const shapes: Shape[] = [new geo.Square(2), new geo.Circle(1)];
class Wide extends geo.Square {
  constructor(side: number) { super(side); }
  area(): number { return this.side * this.side * geo.scale; }
}
shapes.push(new Wide(3));
let sum = 0;
for (let i = 0; i < shapes.length; i++) sum += shapes[i].area();
console.log(sum, geo.describe(shapes[2]), shapes[0] instanceof geo.Square, shapes[1] instanceof geo.Square);
const g: geo.Square = new geo.Square(4);
console.log(g.area(), geo.renamed(3), geo.unit);
// Files that import each other.
console.log(even(10), odd(7), even(3));
// `Error` here is the built-in one; the other file has its own.
console.log(attempt(1), attempt(-1));
try { throw new Error("built in"); } catch (e) {
  if (e instanceof Failure) console.log("wrong");
  if (e instanceof Error) console.log(e.message);
}
console.log(pick([3, 4, 5], (x: number) => x > 3), pick(["a", "b"], (x: string) => x === "b"));
