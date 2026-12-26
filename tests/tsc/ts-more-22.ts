interface AIter<T> { next(): Promise<IteratorResult<T, any>>; }
class Q<T> { #xs: T[]; constructor(xs: T[]) { this.#xs = xs; } [Symbol.asyncIterator](): AIter<T> { return { next: () => { if (this.#xs.length) return Promise.resolve({ value: this.#xs.shift()!, done: false }); return Promise.resolve({ value: undefined, done: true }); } }; } }
(async () => { for await (const x of new Q(["a", "b"])) console.log(x.toUpperCase()); })();
