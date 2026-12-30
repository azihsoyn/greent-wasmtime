let a = 1, b = 2; for (let i = 0; i < 3; i++, [a, b] = [b, a + b]) { } console.log(a, b);
