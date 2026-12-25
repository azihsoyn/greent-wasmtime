import { same } from "greent:same";

export function inspect(x: unknown): string { return __inspect(x); }
export function format(...args: unknown[]): string { return __format(...args); }
export function isDeepStrictEqual(a: unknown, b: unknown): boolean { return same(a, b, true); }
