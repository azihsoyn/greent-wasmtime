async function* gen(n: number) { for (let i = 0; i < n; i++) yield i; }
async function* gen2(n: number): AsyncIterable<number> { for (let i = 0; i < n; i++) yield i * 2; }
async function sum(xs: AsyncIterable<number>): Promise<number> { let s = 0; for await (const x of xs) s += x; return s; }
async function* map<T, U>(xs: AsyncIterable<T>, f: (x: T) => U): AsyncGenerator<U> { for await (const x of xs) yield f(x); }
class Q<T> implements AsyncIterable<T> { #xs: T[]; constructor(xs: T[]) { this.#xs = xs; } [Symbol.asyncIterator](): AsyncIterator<T> { return { next: async () => this.#xs.length ? { value: this.#xs.shift()!, done: false } : { value: undefined, done: true } }; } }
(async () => { console.log(await sum(gen(4)), await sum(gen2(3)), await sum(map(gen(3), (x) => x + 1)), await sum(new Q([5, 6])));
  const it = gen(2)[Symbol.asyncIterator](); console.log(await it.next(), (await it.next()).value, (await it.next()).done); })();
