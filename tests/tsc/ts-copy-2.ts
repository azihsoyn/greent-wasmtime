interface One { a: number } interface Two extends One { b: string }
const two: Two = { a: 1, b: "x" }; const one: One = two; const u: unknown = one;
console.log(JSON.stringify(one), JSON.stringify({ ...one }), JSON.stringify({ x: one }));
const o = { ...one, c: 1 }; console.log(JSON.stringify(o)); console.log(JSON.stringify([one]), one, [one], { x: one });
