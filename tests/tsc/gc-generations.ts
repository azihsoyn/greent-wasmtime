import { go } from "greent:threads";
class Item { id: number; next: Item | null; constructor(id: number, next: Item | null) { this.id = id; this.next = next; } }
function list(id: number): Item { let l: Item | null = null; for (let j = 0; j < 100; j++) l = new Item(id + j, l); return l!; }
function check(l: Item | null, id: number): boolean { let j = 99; while (l !== null) { if (l.id !== id + j) return false; j--; l = l.next; } return j === -1; }
const N = 6;
const all: Item[][] = [];
for (let t = 0; t < N; t++) all.push([]);
function work(t: number): number {
  const mine = all[t]; let bad = 0, x = t + 1;
  for (let i = 0; i < 4000; i++) mine.push(list(i * 100));
  for (let r = 0; r < 60000; r++) { x = (x * 1103 + 12345) % 1000003; const at = x % 4000; if (!check(mine[at], at * 100)) bad++; mine[at] = list(at * 100); }
  // Large arrays go to the old part directly.
  for (let r = 0; r < 40; r++) { const big: Item[] = []; for (let i = 0; i < 20000; i++) big.push(new Item(i, null)); for (let i = 0; i < 20000; i++) if (big[i].id !== i) bad++; }
  for (let i = 0; i < 4000; i++) if (!check(mine[i], i * 100)) bad++;
  return bad;
}
console.log((await Promise.all([0, 1, 2, 3, 4, 5].map((t) => go(() => work(t))))).join(" "));
