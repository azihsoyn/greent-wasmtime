import { Geo, Shown } from "./imports/spaces.ts";

// Namespaces: declarations with a name in front.
namespace Shapes {
  const unit = 2;
  export const count = 3;
  export let used = 0;
  export interface Box {
    w: number;
    h: number;
  }
  export type Name = "box" | "line";
  export function area(b: Box): number {
    used++;
    return b.w * b.h * unit;
  }
  export function twice(unit: number): number {
    return unit * count + helper(unit);
  }
  function helper(n: number): number {
    return n + unit;
  }
  export class Line {
    static made = 0;
    length: number;
    constructor(length: number) {
      this.length = length;
      Line.made++;
    }
    box(): Box {
      return { w: this.length, h: 1 };
    }
  }
}

const b: Shapes.Box = { w: 2, h: 3 };
const name: Shapes.Name = "box";
console.log(Shapes.area(b), Shapes.count, Shapes.used, name);
console.log(Shapes.twice(10));
const l = new Shapes.Line(5);
console.log(Shapes.area(l.box()), Shapes.Line.made, l);
Shapes.used = 10;
Shapes.area(b);
console.log(Shapes.used);

// Another block of the same one sees what the first exports.
namespace Shapes {
  const unit = 100;
  export function volume(b: Box, d: number): number {
    return area(b) * d + unit;
  }
}
console.log(Shapes.volume(b, 2));

// One in another.
namespace App.Config {
  export const port = 80;
}
namespace App {
  export namespace Log {
    export const lines: string[] = [];
    export function add(s: string): void {
      lines.push(prefix + s + Config.port);
    }
  }
  const prefix = "> ";
  export class Service extends Shapes.Line {
    start(): void {
      Log.add("start " + this.length);
    }
  }
}
new App.Service(7).start();
App.Log.add("b");
console.log(App.Log.lines, App.Config.port + 1);

// Locals can have the same names.
function f(area: number): number {
  const count = 1;
  return area + count + Shapes.count;
}
console.log(f(1));
console.log(Shapes.area.name, new App.Service(1).constructor.name);
[1, 2].map(Shapes.twice).forEach((n) => console.log(n));

// Of another file.
const corner: Geo.P = { x: 3, y: 4 };
console.log(Geo.dist(Geo.zero, corner), Geo.Deep.v, Shown.h, Geo.Side.Right);
