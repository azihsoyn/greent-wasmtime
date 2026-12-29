// `changing` keeps this file from being an object, but not what is inside.
export * as lists from "./lists.ts";
export * from "./mixed.ts";
export let changing = 0;
export function change(): number { return ++changing; }
