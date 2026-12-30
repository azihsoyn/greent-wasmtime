class A { m() { return 1; } } class F { value = [new A(), 3]; w() { const n = { node: this.value[0] }; return !("m" in n.node); } } console.log(new F().w());
