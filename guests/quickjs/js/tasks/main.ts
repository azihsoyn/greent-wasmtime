// go(): parallel speedup, results, errors, nested tasks, functions that cannot
// be sent, and many small tasks. Lines starting with "time" vary; the others
// are checked by scripts/check.sh.
import { go } from "qjs:tasks";
import { fib, sumOfFibs, fail, add, closure } from "./work.ts";

export function inMain(): number {
    return 1;
}

const N = 27, K = Math.min(6, navigator.hardwareConcurrency);
let t = Date.now();
for (let i = 0; i < K; i++) fib(N);
const serial = Date.now() - t;
t = Date.now();
const rs = await Promise.all(Array.from({ length: K }, () => go(fib, N)));
print(`time fib(${N}) x${K}: serial ${serial} ms, go ${Date.now() - t} ms`);
print(`results ${rs.every((r) => r === fib(N))}`);
print(`nested ${await sumOfFibs([10, 20, 25])} ${await go(sumOfFibs, [10, 20, 25])}`);
try { await go(fail, 3); } catch (e) { print(`error ${e instanceof RangeError} ${e.message}`); }
print(`closure ${await go(closure)}`);
for (const f of [(x: number) => x, add.bind(null, 1), inMain]) {
    try { await go(f as any, 1); print("sent"); } catch (e) { print(`refused ${e.name}: ${e.message}`); }
}
const M = 10000;
t = Date.now();
const many = await Promise.all(Array.from({ length: M }, (_, i) => go(add, i, 1)));
print(`many ${M} ${many.every((r, i) => r === i + 1)}`);
print(`time many ${Date.now() - t} ms`);
