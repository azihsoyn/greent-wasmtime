const a = [5, undefined, 1, , 3]; console.log(a.slice().sort((x, y) => x - y), a.toSorted((x, y) => x - y), [3, undefined, 10, 1].sort(), ["b", undefined, "a"].sort((x, y) => (x < y ? -1 : 1)));
