// Uses Date, RegExp, Map/Set, typed arrays and WeakRef before reading their
// global bindings (QuickJS creates them lazily in this build), then replaces
// and deletes bindings before they are read. Prints one line each.
const r = [];
r.push(/a+/.test("caab"));                       // a regexp literal
r.push("abc".match("b")[0]);                       // String.prototype.match builds a RegExp
r.push([..."a1b2".matchAll("\\d")].length);
r.push(JSON.stringify(Object.groupBy([1, 2, 3], x => x % 2)));
const re = /x/g;
r.push(Object.getPrototypeOf(re) === RegExp.prototype, re instanceof RegExp);
const m = new (globalThis.Map)([[1, 2]]);
r.push(m.get(1), Object.getPrototypeOf(m) === Map.prototype, m[Symbol.iterator]().next().value.join());
r.push(new Uint8Array([1, 2, 3]).reduce((a, b) => a + b), new DataView(new ArrayBuffer(4)).byteLength);
r.push(typeof Atomics.add, new Date(0).toISOString(), typeof WeakRef.prototype.deref);
r.push(Object.prototype.toString.call(new Float64Array(1)), Object.getPrototypeOf(Int8Array) === Object.getPrototypeOf(Uint8Array));
print(r.join(" "));
delete globalThis.Set;
globalThis.WeakMap = 42;
print(typeof globalThis.Set, globalThis.WeakMap, typeof FinalizationRegistry, Object.prototype.toString.call(new Map()));
