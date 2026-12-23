import { odd } from "./odd.ts";
export function even(n: number): boolean { return n === 0 ? true : odd(n - 1); }
export { odd };
