function g<T>(n: number, v?: T): T | undefined { return n > 1 ? v : undefined; } console.log(g(1), g(2, "a"), g<number>(2)); const h = <T,>(xs?: T[]) => xs?.length ?? 0; console.log(h(), h([1]));
