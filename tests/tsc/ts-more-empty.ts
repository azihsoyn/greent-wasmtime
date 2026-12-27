const f = (n: number): string[] => [`${n}`];
console.log([..."ab"].flatMap((k) => k === "a" ? [k] : []), [...["x"], ...[1].flatMap((n) => f(n))]);
