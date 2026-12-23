const wait = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
async function* ticks(n: number) { for (let i = 0; i < n; i++) { await wait(1); yield i; } }
async function* doubled(xs: AsyncIterable<number>): AsyncGenerator<number> { for await (const x of xs) yield x * 2; }
async function* closing() { try { yield 1; yield 2; } finally { await wait(1); console.log("closed"); } }
async function main(): Promise<void> {
  for await (const x of ticks(3)) console.log(x);
  for await (const x of doubled(ticks(3))) console.log(x);
  for await (const x of closing()) { console.log(x); break; }
  for await (const x of [Promise.resolve(1), Promise.resolve(2)]) console.log(x);
  for await (const x of ["a", "b"]) console.log(x);
  const g = ticks(2);
  console.log(await Promise.all([g.next(), g.next(), g.next()]));
  const source = {
    [Symbol.asyncIterator]() {
      let i = 0;
      return { async next() { i++; return { done: i > 2, value: i }; } };
    },
  };
  for await (const x of source) console.log("own", x);
}
await main();
console.log("top level", await Promise.resolve(3));
for await (const x of ticks(2)) console.log("top", x);
const t = setInterval(() => { n++; console.log("tick", n); if (n === 3) clearInterval(t); }, 20);
let n = 0;
const never = setTimeout(() => console.log("never"), 5);
clearTimeout(never);
setTimeout((a: string, b: number) => console.log(a, b), 300, "args", 2);
setImmediate(() => console.log("immediate"));
console.log(Promise.resolve(5), new Promise<number>(() => {}), Promise.resolve({ a: 1 }));
let timer: ReturnType<typeof setTimeout> | null = null;
function debounce(f: () => void, ms: number): () => void { return () => { if (timer) clearTimeout(timer); timer = setTimeout(f, ms); }; }
const d = debounce(() => console.log("debounced"), 600);
d(); d(); d();
