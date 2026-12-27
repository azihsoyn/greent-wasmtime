const len = (xs: unknown[]): number => xs.length; const nums = [1, 2, 3]; console.log(len(nums), len(["a"]));
function show(xs: any[]): string { return xs.map((x) => String(x)).join(); } console.log(show(nums));
function sum(xs: (string | number)[]) { let n = 0; for (const x of xs) n += typeof x === "number" ? x : x.length; return n; } const ss = ["a", "bc"]; console.log(sum(nums), sum(ss), sum([1, "abc"]));
function first(xs: readonly unknown[], d = 0) { return xs[d]; } console.log(first(nums), first(ss, 1), Map.groupBy(new Set([1, 2, 3]), (n) => n % 2), Object.groupBy(new Map([["a", 1]]), ([k]) => k));
