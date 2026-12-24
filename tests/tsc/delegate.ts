function* inner(): Generator<number, string, string> { const a = yield 1; const b = yield 2; return a + b; }
function* outer(): Generator<number, void, string> { const r = yield* inner(); console.log(r); const q = yield 3; console.log(q); }
const it = outer(); it.next(); it.next("x"); console.log(it.next("y")); it.next("last");
console.log([1, 2, 3].reduceRight((a, b) => a * 10 + b), ["x", "y"].reduceRight((a, b) => a + b));
function then(ok: any): void { Promise.resolve("a").then(ok); }
then((v: any) => console.log(v));
