import * as base from "./square.ts";
export default class extends base.Shape {
  r: number;
  constructor(r: number) { super(); this.r = r; }
  area(): number { return 3 * this.r * this.r; }
}
