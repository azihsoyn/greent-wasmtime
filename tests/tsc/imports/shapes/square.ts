import { log } from "../log.ts";
log("square starts");
const scale = 1;
export class Shape {
  name(): string { return "shape"; }
  area(): number { return 0; }
}
export class Square extends Shape {
  side: number;
  constructor(side: number) { super(); this.side = side; }
  name(): string { return "square"; }
  area(): number { return this.side * this.side * scale; }
}
export default "not exported by the star";
