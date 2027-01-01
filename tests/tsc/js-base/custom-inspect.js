const C = Symbol.for("nodejs.util.inspect.custom"); class A { [C]() { return "AA"; } } console.log(new A()); const w = {}; w.A = class { [C]() { return "BB"; } }; console.log(new w.A());
