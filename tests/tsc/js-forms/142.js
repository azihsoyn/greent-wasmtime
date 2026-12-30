const m = new Map([[1, 2]]); function f(store) { return store.get === Map.prototype.get; } console.log(f(m), f({ get() { } }));
