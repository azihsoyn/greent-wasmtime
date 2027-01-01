function f() { const K = Symbol("k"); return class { [K] = 1; has(o) { return K in o; } }; } const A = f(); console.log(new A().has(new A()), new A().has({}));
