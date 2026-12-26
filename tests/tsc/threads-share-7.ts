import { go } from "greent:threads"; import { threadId } from "node:worker_threads";
const N = 400, T = 8; const all = Array.from({ length: N }, () => Promise.withResolvers<number>()); let wrong = 0;
const sums = await Promise.all(Array.from({ length: T }, (_, t) => go(async () => {
  const me = threadId; let s = 0; const mine = all.map(({ promise }, i) => promise.then((x) => { if (threadId !== me) wrong++; return x + (i & 1); }));
  for (let i = t; i < N; i += T) { if (i % 3 === 0) await null; if (i % 7 === 0) all[i].reject(new Error("e")); else all[i].resolve(i); }
  for (const r of await Promise.allSettled(mine)) s += r.status === "fulfilled" ? r.value : 1; return s; })));
console.log(new Set(sums).size, sums[0], wrong);
