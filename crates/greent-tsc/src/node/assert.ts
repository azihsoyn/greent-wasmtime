import { same } from "greent:same";

type Message = string | Error | undefined;

export class AssertionError extends Error {
  code: string = "ERR_ASSERTION";
  actual: unknown;
  expected: unknown;
  operator: string;
  generatedMessage: boolean;
  constructor(message: string, actual: unknown, expected: unknown, operator: string, generated: boolean) {
    super(message);
    this.name = "AssertionError";
    this.actual = actual;
    this.expected = expected;
    this.operator = operator;
    this.generatedMessage = generated;
  }
}

function failed(message: Message, own: string, actual: unknown, expected: unknown, operator: string): never {
  if (message instanceof Error) throw message;
  // Node adds the two values to a message of the program.
  const more = operator === "strictEqual" && typeof message === "string" && __kind(actual) < 5 && __kind(expected) < 5;
  throw new AssertionError(typeof message !== "string" ? own : more ? message + "\n\n" + __inspect(actual) + " !== " + __inspect(expected) + "\n" : message, actual, expected, operator, message === undefined);
}
function two(why: string, a: unknown, b: unknown, op: string): string {
  return why + "\n\n" + __inspect(a) + " " + op + " " + __inspect(b) + "\n";
}

export function ok(x: unknown, message?: Message): void {
  if (!x) failed(message, "The expression evaluated to a falsy value", x, true, "==");
}
export default ok;
export * as strict from "node:assert/strict";
export function equal(a: unknown, b: unknown, message?: Message): void {
  if (!(a === b || (a !== a && b !== b) || __looseEqual(a, b))) failed(message, __inspect(a) + " == " + __inspect(b), a, b, "==");
}
export function notEqual(a: unknown, b: unknown, message?: Message): void {
  if (a === b || __looseEqual(a, b)) failed(message, __inspect(a) + " != " + __inspect(b), a, b, "!=");
}
export function strictEqual(a: unknown, b: unknown, message?: Message): void {
  if (!__Object_is(a, b)) failed(message, two("Expected values to be strictly equal:", a, b, "!=="), a, b, "strictEqual");
}
export function notStrictEqual(a: unknown, b: unknown, message?: Message): void {
  if (__Object_is(a, b)) failed(message, "Expected \"actual\" to be strictly unequal to: " + __inspect(b), a, b, "notStrictEqual");
}
export function deepEqual(a: unknown, b: unknown, message?: Message): void {
  if (!same(a, b, false)) failed(message, two("Expected values to be loosely deep-equal:", a, b, "should loosely deep-equal"), a, b, "deepEqual");
}
export function deepStrictEqual(a: unknown, b: unknown, message?: Message): void {
  if (!same(a, b, true)) failed(message, two("Expected values to be strictly deep-equal:", a, b, "should equal"), a, b, "deepStrictEqual");
}
export function notDeepStrictEqual(a: unknown, b: unknown, message?: Message): void {
  if (same(a, b, true)) failed(message, "Expected \"actual\" not to be strictly deep-equal to: " + __inspect(b), a, b, "notDeepStrictEqual");
}
export function notDeepEqual(a: unknown, b: unknown, message?: Message): void {
  if (same(a, b, false)) failed(message, "Expected \"actual\" not to be loosely deep-equal to: " + __inspect(b), a, b, "notDeepEqual");
}
export function fail(message?: Message): never { return failed(message, "Failed", undefined, undefined, "fail"); }
export function match(s: string, r: RegExp, message?: Message): void {
  if (!r.test(s)) failed(message, "The input did not match the regular expression " + __inspect(r) + ". Input:\n\n" + __inspect(s) + "\n", s, r, "match");
}

function fits(e: unknown, want: unknown): boolean {
  if (want instanceof RegExp) return want.test("" + e);
  if (typeof want === "function") {
    const f = want as (e: unknown) => unknown;
    return f(e) === true;
  }
  for (const [k, v] of __entriesOf(want)) {
    const got: unknown = (e as any)[k];
    if (!(v instanceof RegExp && typeof got === "string" ? v.test(got) : same(got, v, true))) return false;
  }
  return true;
}
export function throws(f: () => unknown, want?: unknown, message?: string): void {
  try {
    f();
  } catch (e) {
    if (want !== undefined && typeof want !== "string" && !fits(e, want)) throw e;
    return;
  }
  failed(typeof want === "string" ? want : message, "Missing expected exception.", undefined, want, "throws");
}
export function doesNotThrow(f: () => unknown): void { f(); }
export async function rejects(p: Promise<unknown>, want?: unknown): Promise<void> {
  try {
    await p;
  } catch (e) {
    if (want !== undefined && typeof want !== "string" && !fits(e, want)) throw e;
    return;
  }
  failed(undefined, "Missing expected rejection.", undefined, want, "rejects");
}
