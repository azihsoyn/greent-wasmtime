import { even } from "./even.ts";
export function odd(n: number): boolean { return n === 0 ? false : even(n - 1); }
