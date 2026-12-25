function f(l) { return [typeof l.then, typeof l.sort, l.sort ? l.sort.name : ""]; } console.log(f([1]), f(Promise.resolve()), f({ sort: 1 }), f({ then() { } }));
