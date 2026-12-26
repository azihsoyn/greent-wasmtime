console.log([1, [2, [3, [4]]]].flat(Infinity));
type Nested = number | Nested[]; const n: Nested[] = [1, [2, [3]], []]; console.log(n.flat(Infinity), n.flat());
