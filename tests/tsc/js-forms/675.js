const a = [1, , 3]; console.log(a, 1 in a, a[1] === undefined, typeof a[1]); let n = 0; a.forEach(() => n++); console.log(n, a.map((x) => x * 2), a.filter(() => true));
