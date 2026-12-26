interface One { a: number; q?: string } interface Two extends One { b: string }
const two: Two = { a: 1, b: "x" }; const one: One = two;
const { a, ...rest } = one; console.log(a, rest, Object.keys(rest)); const f = ({ q, ...r }: One) => r; console.log(f(one), f({ a: 5, q: "z" }));
