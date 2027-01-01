function A() { this.x = 1; } Object.defineProperty(A, "make", { value: function () { return new A(); } }); console.log(A.make(), Object.keys(A));
