const f = (x) => x.constructor; console.log(f(1n) === BigInt, f(Symbol()) === Symbol, f(1n).name, f(1n)(5));
