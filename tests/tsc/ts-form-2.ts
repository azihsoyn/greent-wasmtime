const f = <T,>(x: T, { times = 3 } = {}): T[] => Array(times).fill(x); console.log(f("a"), f(1, { times: 1 }));
