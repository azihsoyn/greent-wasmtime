function f<T>(x: T, { times = 3, when = (_e: unknown) => true } = {}): T[] { return when(x) ? Array(times).fill(x) : []; } console.log(f("a"), f(1, { times: 1 }), f(1, { when: (e) => e === 2 }));
