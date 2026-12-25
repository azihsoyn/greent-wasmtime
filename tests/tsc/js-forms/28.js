function f(l) { return !!(l && l.then); } console.log(f(Promise.resolve(1)), f([1]), f(null));
