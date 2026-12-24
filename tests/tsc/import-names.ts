// Names that two files declare are renamed; those of fields are not.
import { named, size as length } from "./imports/names.ts";
const name = "mine";
function size(): number { return 5; }
console.log(name, size(), length("abc"), named({ size: 7 }), Object.keys(named({ size: 1 })));
function log(x: string): void { console.log(x); }
function twice(x: string): void { return log(x + x); }
twice("ab");
class Parser { fail(m: string): never { throw new Error(m); } get(x: number | undefined): number { if (x === undefined) this.fail("missing"); return x + 1; } }
try { console.log(new Parser().get(1)); new Parser().get(undefined); } catch (e) { console.log((e as Error).message); }
