const a: any = JSON.parse('[1,"x",[2,3],{"k":1}]'); for (const x of a) console.log(x); console.log([...a].length);
const m: any = new Map<string, number>([["a", 1], ["b", 2]]); (m as Map<string, number>).delete("a"); for (const e of m) console.log(e); const s: any = new Set([1, 2]); let n = 0; for (const x of s) n += x as number; console.log(n);
const st: any = "añ𝒳"; for (const c of st) console.log(c); const t: any = new Uint8Array([7, 8]); for (const x of t) console.log(x);
async function f(xs: any): Promise<number> { let n = 0; for (const x of xs) { await null; n += x as number; } return n; } console.log(await f([1, 2, 3]));
try { const o: any = JSON.parse('{"a":1}'); for (const x of o) console.log(x); } catch (e) { console.log((e as Error).name); }
