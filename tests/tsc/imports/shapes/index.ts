export * from "./square.ts";
export { default as Circle } from "./circle.ts";
export { twice as renamed } from "../effect.ts";
export const scale = 0.5;
export const unit = "cm";
import { Shape } from "./square.ts";
export function describe(s: Shape): string { return `${s.name()} ${s.area()}${unit}`; }
