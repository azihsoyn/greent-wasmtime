const s = Symbol("d"), o = { [s]: 1, a: 2, [Symbol.iterator]: null }; console.log(Object.getOwnPropertySymbols(o), Object.getOwnPropertySymbols(o)[1] === Symbol.iterator, Reflect.ownKeys(o).length);
