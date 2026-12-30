const f = (x) => [typeof x.forEach, typeof x.then, typeof x.next, typeof x.map].join(); console.log(f([].values()), f(new Map().keys()), f("ab"[Symbol.iterator]()), f((function* () {})()), f([1]));
