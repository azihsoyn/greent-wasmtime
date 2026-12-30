// Whether two values are the same as `assert.deepStrictEqual` sees them, or
// `assert.deepEqual` if not `strict`.
export function same(a: unknown, b: unknown, strict: boolean): boolean { return equal(a, b, strict, [], []); }

function entries(x: unknown): [unknown, unknown][] {
  const out: [unknown, unknown][] = [];
  if (x instanceof Map) for (const [k, v] of x as Map<unknown, unknown>) out.push([k, v]);
  else for (const v of x as Set<unknown>) out.push([v, v]);
  return out;
}

function equal(a: unknown, b: unknown, strict: boolean, left: unknown[], right: unknown[]): boolean {
  if (__Object_is(a, b)) return true;
  if (typeof a === "function" || typeof b === "function") return a === b;
  const ka = __kind(a), kb = __kind(b);
  if (ka < 6 || kb < 6) return !strict && (a === b || (ka < 6 && kb < 6 && __looseEqual(a, b)));
  if (ka !== kb || __tag(a) !== __tag(b) || (strict && __typeName(a) !== __typeName(b))) return false;
  for (let i = 0; i < left.length; i++) if (left[i] === a && right[i] === b) return true;
  left.push(a);
  right.push(b);
  const r = parts(a, b, strict, left, right);
  left.pop();
  right.pop();
  return r;
}

function parts(a: unknown, b: unknown, strict: boolean, left: unknown[], right: unknown[]): boolean {
  if (a instanceof Date && b instanceof Date) return __Object_is(a.getTime(), b.getTime());
  if (a instanceof RegExp && b instanceof RegExp) return a.source === b.source && a.flags === b.flags;
  if (a instanceof Error && b instanceof Error && (a.message !== b.message || a.name !== b.name)) return false;
  if (a instanceof Map || a instanceof Set) {
    const x = entries(a), y = entries(b);
    if (x.length !== y.length) return false;
    for (const [k, v] of x) {
      const at = y.findIndex((e) => equal(k, e[0], strict, left, right) && equal(v, e[1], strict, left, right));
      if (at < 0) return false;
      y.splice(at, 1);
    }
    return true;
  }
  if (a instanceof ArrayBuffer && b instanceof ArrayBuffer) {
    const x = new Uint8Array(a), y = new Uint8Array(b);
    return x.length === y.length && x.every((v, i) => v === y[i]);
  }
  if (a instanceof DataView && b instanceof DataView) {
    const x = new Uint8Array(a.buffer, a.byteOffset, a.byteLength), y = new Uint8Array(b.buffer, b.byteOffset, b.byteLength);
    return x.length === y.length && x.every((v, i) => v === y[i]);
  }
  const x = __entriesOf(a), y = __entriesOf(b);
  if (x.length !== y.length) return false;
  for (const [k, v] of x) {
    const at = y.findIndex((e) => e[0] === k);
    if (at < 0 || !equal(v, y[at][1], strict, left, right)) return false;
  }
  return true;
}
