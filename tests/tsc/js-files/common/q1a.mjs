export function isB(x) { return typeof x === "bigint"; }
export var isArray = Array.isArray;
export function isC(x) { return Array.isArray(x) || isB(x); }
