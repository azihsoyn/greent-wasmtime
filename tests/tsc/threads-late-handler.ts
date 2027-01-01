// A promise that another thread rejects before the one that made it has come to
// the handler, which is in the same turn.
import { go } from "greent:threads";
const spin = (ms: number): void => { const end = performance.now() + ms; while (performance.now() < end) { /* busy */ } };
const reject = (n: number): Promise<number> => new Promise((_, no) => { void go(() => no(new RangeError("bad " + n))); });
for (let i = 0; i < 3; i++) {
  const p = reject(i);
  spin(30);
  console.log(await p.catch((e: Error) => e.message));
}
const both = [reject(7), reject(8)];
spin(30);
console.log((await Promise.allSettled(both)).map((r) => r.status));
