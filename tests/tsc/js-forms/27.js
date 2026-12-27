function f(l) { return typeof l.then === "function" && typeof l.catch === "function"; } console.log(f(Promise.resolve(1)), f([1]), f({ then() { }, catch() { } }));
