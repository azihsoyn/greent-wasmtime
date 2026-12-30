let a = 1, b = 2; const f = () => ([a, b] = [b, a]); f(); console.log(a, b);
