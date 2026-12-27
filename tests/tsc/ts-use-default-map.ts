const run = (n: string, env: Map<string, number> = new Map()): number => env.get(n) ?? -1;
console.log(run("a"), run("a", new Map([["a", 1]])));
function add(x: number, to: Set<number> = new Set()): Set<number> { return to.add(x); } console.log(add(1), add(1, new Set([2])));
