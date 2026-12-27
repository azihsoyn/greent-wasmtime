// A map-reduce over several threads, written with almost no types.
import { go, Mutex, Channel } from "greent:threads";
function* chunks(xs, n) { for (let i = 0; i < xs.length; i += n) yield xs.slice(i, i + n); }
const merge = (a, b) => { for (const k in b) a[k] = (a[k] ?? 0) + b[k]; return a; };
async function mapReduce(items, map, workers) {
  const jobs = new Channel<any>(4), lock = new Mutex(), total = {};
  const running = [];
  for (let w = 0; w < workers; w++) running.push(go(async () => {
    const mine = {}; let seen = 0;
    for await (const job of jobs) for (const x of job) { seen++; for (const [k, v] of map(x)) mine[k] = (mine[k] || 0) + v; }
    lock.run(() => merge(total, mine));
    return seen;
  }));
  for (const c of chunks(items, 16)) await jobs.send(c);
  jobs.close();
  let seen = 0; for (const n of await Promise.all(running)) seen += n;
  return { total, seen };
}
const items = []; for (let i = 0; i < 1000; i++) items.push({ id: i, tag: ["red", "green", "blue"][i % 3], n: i % 10 });
const { total, seen } = await mapReduce(items, x => [[x.tag, x.n], ["even", x.id % 2 ? 0 : 1]], 6);
console.log(seen, Object.entries(total).sort(([a], [b]) => (a < b ? -1 : 1)));
const fib = n => (n < 2 ? n : fib(n - 1) + fib(n - 2));
const parts = []; for (let i = 0; i < 6; i++) parts.push(go(() => fib(15 + i)));
console.log(await Promise.all(parts));
let best = null; for (const [k, v] of Object.entries(total)) if (!best || v > best.v) best = { k, v }; console.log(best);
