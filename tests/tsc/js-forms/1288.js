class Z { n = 1; get b() { return function (k) { return this.n + k; }; } } console.log(new Z().b(2));
