class Cell { v: Cell | null = null; n: number; constructor(n: number) { this.n = n; } }
const cells: Cell[] = []; for (let i = 0; i < 1024; i++) cells.push(new Cell(i));
function run(n: number): number { let s = 0; for (let i = 0; i < n; i++) { const a = cells[i & 1023]; const b = cells[(i * 7) & 1023]; a.v = b; s = (s + a.n) | 0; } return s; }
let trash: Cell | null = null; for (let i = 0; i < 30000000; i++) trash = new Cell(i);
const t = performance.now(); const s = run(200000000); console.log(`ms ${(performance.now() - t).toFixed(1)} worst 0 ${s} ${trash!.n}`);
