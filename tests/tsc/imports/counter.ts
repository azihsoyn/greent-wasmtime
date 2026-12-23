import { log } from "./log.ts";
log("counter starts");
export let count = 0;
let total = 1000;
const hidden = 3;
export const limit = 2147483647 + hidden;
export function bump(by: number): void { count += by; total += step(by); }
function step(by: number): number { return by * hidden; }
const label = "counter";
export { label };
export class Box<T> {
  value: T;
  count: number = 1;
  constructor(value: T) { this.value = value; }
  get(): T { this.count++; return this.value; }
}
export default total + 0.5;
