const s = Symbol("d"), o = { [s]: 1, a: 2 }; console.log(Reflect.ownKeys(o)); const p = { b: 1, [Symbol.iterator]: null }; console.log(Reflect.ownKeys(p), Object.keys(p));
