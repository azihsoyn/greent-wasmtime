type Nest = number | Nest[]; const flat = (n: Nest): number[] => typeof n === "number" ? [n] : n.flatMap(flat); console.log(flat([1, [2, [3, 4]], []]));
