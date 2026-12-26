const words = function* (n: number): Generator<number> { yield n; if (n) yield* words(n - 1); }; console.log([...words(2)]);
