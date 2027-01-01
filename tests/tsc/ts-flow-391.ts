function* g(): Generator<number, string> { yield 1; return "end"; }
class K { v: number; constructor(v: number) { this.v = v; } *[Symbol.iterator](): Generator<number, number> { yield 0; return this.v; } }
async function* h(): AsyncGenerator<number, string> { const v = yield* g(); return v + "!"; }
async function* k(): AsyncGenerator<number, number> { const v = yield* new K(4); return v * 2; }
function* m(): Generator<number, number> { const v = yield* new K(5); return v * 2; }
async function main() {
  const a = h(); console.log(await a.next(), await a.next());
  const b = k(); console.log(await b.next(), await b.next());
  const c = m(); console.log(c.next(), c.next());
}
main();
