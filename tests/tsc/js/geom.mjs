import { hyp as length, count } from "./math.mjs";
export class Vec { constructor(x, y) { this.x = x; this.y = y; } add(o) { return new Vec(this.x + o.x, this.y + o.y); } len() { return length(this.x, this.y); } }
export default function origin() { return new Vec(0, 0); }
export const { unit, far = 9 } = { unit: new Vec(1, 1) }; export const list = [new Vec(3, 4)]; var i = "geom"; for (var j = 0; j < 2; j++) { var inner = j; } export { inner as last, i as name }; export const seen = () => count;
