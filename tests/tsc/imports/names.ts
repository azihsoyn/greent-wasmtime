export function size(x: string): number { return x.length; }
export type Named = { size: number; name: string };
const name = "n";
export function named(o: { size: number }): Named { return { size: o.size, name }; }
