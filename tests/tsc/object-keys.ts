// `object`, functions and arrays as the keys of maps.
const weak = new WeakMap<object, number>();
const byFunction = new Map<() => number, number>();
const byList = new Map<number[], string>();
const any = new Map<unknown, number>();
const set = new Set<() => number>();
const functions: (() => number)[] = [], lists: number[][] = [], objects: { i: number }[] = [];
for (let i = 0; i < 500; i++) {
  const f = () => i, l = [i], o = { i };
  functions.push(f); lists.push(l); objects.push(o);
  weak.set(o, i); weak.set(l, i + 1000); weak.set(f, i + 2000);
  byFunction.set(f, i); byList.set(l, "l" + i); set.add(f);
  any.set(f, i); any.set(l, i + 1); any.set(o, i + 2); any.set(i, i + 3); any.set("" + i, i + 4);
}
let wrong = 0;
for (let i = 0; i < 500; i++) {
  if (weak.get(objects[i]) !== i || weak.get(lists[i]) !== i + 1000 || weak.get(functions[i]) !== i + 2000) wrong++;
  if (byFunction.get(functions[i]) !== i || byList.get(lists[i]) !== "l" + i || !set.has(functions[i])) wrong++;
  if (any.get(functions[i]) !== i || any.get(lists[i]) !== i + 1 || any.get(objects[i]) !== i + 2 || any.get(i) !== i + 3 || any.get("" + i) !== i + 4) wrong++;
}
console.log(wrong, byFunction.size, byList.size, any.size, set.size);
console.log(byFunction.get(() => 1), byList.get([1]), weak.has({}));
function top(): number { return 1; }
byFunction.set(top, -1);
const other: () => number = top;
console.log(byFunction.get(other), set.has(top), byFunction.delete(top), byFunction.has(top));
