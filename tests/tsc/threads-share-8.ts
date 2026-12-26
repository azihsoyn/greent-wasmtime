import { go } from "greent:threads"; function f<T>(x: T, y = 1): T { return x; }
const p = go(() => ({ a: 1 })), q = Promise.reject(new Error("e")); q.catch(() => 0); console.log(p, Promise.resolve(5)); await p; console.log(p, f(1), f.name, f.length); let last; for (const x of [1, 2]) last = await go(() => x + 1); console.log(last);
