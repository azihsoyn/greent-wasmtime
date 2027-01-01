class D extends Date { constructor(...a) { super(...a); } } const a = new D(5), b = new D(6); console.log(a < b, a > b, a - b, +a, a <= b, [b, a].sort((x, y) => x - y)[0] === a);
