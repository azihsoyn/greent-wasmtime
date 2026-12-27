// Streams of work: async generators merged from several threads, batches, rate and backpressure.
import { go, Channel } from "greent:threads";
type Item<T> = { from: number; value: T }; type Fn<A, B> = (a: A) => B;
async function* produce(id: number, n: number): AsyncGenerator<Item<number>> { for (let i = 0; i < n; i++) { if (i % 5 === 0) await new Promise<void>((r) => setTimeout(r, 0)); yield { from: id, value: id * 100 + i }; } }
async function* merge<T>(...sources: AsyncIterable<T>[]): AsyncGenerator<T, number, undefined> { const ch = new Channel<T>(2); let n = 0; const all = Promise.all(sources.map((s) => go(async () => { for await (const x of s) await ch.send(x); }))).finally(() => ch.close()); for await (const x of ch) { n++; yield x; } await all; return n; }
async function* map<A, B>(s: AsyncIterable<A>, f: Fn<A, B | Promise<B>>): AsyncGenerator<B> { for await (const x of s) yield await f(x); }
async function* batch<T>(s: AsyncIterable<T>, n: number): AsyncGenerator<T[]> { let b: T[] = []; for await (const x of s) { b.push(x); if (b.length === n) { yield b; b = []; } } if (b.length) yield b; }
const collect = async <T,>(s: AsyncIterable<T>): Promise<T[]> => { const out: T[] = []; for await (const x of s) out.push(x); return out; };
const all = await collect(batch(map(merge(produce(1, 12), produce(2, 7), produce(3, 9)), async ({ from, value }) => ({ from, square: value ** 2 })), 5)); console.log(all.map((b) => b.length), all.flat().reduce((s, x) => s + x.square, 0));
for (const id of [1, 2, 3]) { const own = all.flat().filter((x) => x.from === id).map((x) => x.square); console.log(id, own.length, own.every((x, i) => i === 0 || x > own[i - 1])); }
const g = merge(produce(4, 3)); let r = await g.next(); let c = 0; while (!r.done) { c += r.value.value; r = await g.next(); } console.log(c, r.value);
const early = async () => { for await (const x of map(produce(5, 100), (x) => x.value)) { if (x > 503) return x; } return -1; }; console.log(await Promise.all([early(), go(early)]));
