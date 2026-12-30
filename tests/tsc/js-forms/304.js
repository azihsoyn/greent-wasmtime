const x = [1, 2, 3, 4, 5]; const h = (a, b) => x.splice(a, b); console.log(h("1", "2"), x, h(undefined, 1), x, h(0, undefined), x, x.splice("1"), x);
