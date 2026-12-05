// Task functions for main.ts: go() runs them on the pool's workers.
import { go } from "qjs:tasks";

export function fib(n: number): number {
    return n < 2 ? n : fib(n - 1) + fib(n - 2);
}

export async function sumOfFibs(ns: number[]): Promise<number> {
    // tasks may start tasks
    const rs = await Promise.all(ns.map((n) => go(fib, n)));
    return rs.reduce((a, b) => a + b, 0);
}

export function fail(n: number): never {
    throw new RangeError(`no ${n}`);
}

export function add(a: number, b: number): number {
    return a + b;
}

const notExported = () => 1;
export const closure = (() => { const k = 2; return function closure() { return k; }; })();
export { notExported as renamed };
