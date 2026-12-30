export class Js { static k = 7; constructor(x) { this.x = x; } }
export class Js2 extends Js { static k = 8; }
export function pick(b) { return b ? Js : Js2; }
export function is(x, C) { return x instanceof C; }
export function make(C, ...a) { return new C(...a); }
export class Box { constructor(v) { this.v = v; } get twice() { return this.v * 2; } set twice(x) { this.v = x / 2; } }
export function put(o, k, v) { o[k] = v; return o; }
export function randomBytes(n = 32) {
  const cr = typeof globalThis === "object" ? globalThis.crypto : null;
  if (typeof cr?.getRandomValues !== "function") throw new Error("crypto.getRandomValues must be defined");
  return cr.getRandomValues(new Uint8Array(n));
}
