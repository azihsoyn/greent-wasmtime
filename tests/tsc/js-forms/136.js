let a, b, t = true; t && ([a, b] = [5, 6]); t ? ({ a } = { a: 9 }) : 0; console.log(a, b);
