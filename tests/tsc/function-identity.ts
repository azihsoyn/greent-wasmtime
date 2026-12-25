const f = (x: number): number => x; type A = (x: number, y: string) => void; function same(a: A, b: A): boolean { return a === b; }
console.log(same(f, f), same(f, (x) => x), f === f); const g: A = f; const list: A[] = [g]; console.log(list.indexOf(f), list.filter((h) => h !== f).length);
