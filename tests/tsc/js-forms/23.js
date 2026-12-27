function f(l) { return typeof l.next === "function" ? 1 : typeof l.reduce === "function" ? 2 : 3; } console.log(f([1]), f({}), f({ next() { } }));
