const memo = (f: (n: number) => number) => (n: number) => f(n);
const fib: (n: number) => number = memo((n) => n < 2 ? n : fib(n - 1) + fib(n - 2));
console.log(fib(10));
function inner(): number { const g: (n: number) => number = memo((n) => n < 2 ? n : g(n - 1) + g(n - 2)); return g(10); }
console.log(inner());
