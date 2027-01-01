// Without threads: old objects that refer to young ones, large arrays, and
// enough garbage for collections of the whole heap.
class Leaf { n: number; s: string; constructor(n: number, s: string) { this.n = n; this.s = s; } }
class Node { left: Node | null = null; right: Node | null = null; leaf: Leaf; key: number; constructor(key: number) { this.key = key; this.leaf = new Leaf(key, "k" + key); } }
function insert(root: Node, key: number): void {
  let at = root;
  for (;;) {
    if (key === at.key) { at.leaf = new Leaf(key, "again" + key); return; }
    const next = key < at.key ? at.left : at.right;
    if (next) { at = next; continue; }
    if (key < at.key) at.left = new Node(key); else at.right = new Node(key);
    return;
  }
}
function sum(at: Node | null): number { return at ? at.leaf.n + at.leaf.s.length + sum(at.left) + sum(at.right) : 0; }
let seed = 42;
const random = (): number => (seed = (seed * 1103515245 + 12345) % 2147483648);
const root = new Node(1073741824);
const map = new Map<string, number[]>();
const ring: (Leaf | null)[] = new Array<Leaf | null>(50000).fill(null);
for (let round = 0; round < 6; round++) {
  for (let i = 0; i < 30000; i++) {
    insert(root, random() % 40000);
    const key = "m" + (random() % 3000);
    const list = map.get(key);
    if (!list) map.set(key, [i]); else if (list.length > 20) map.set(key, list.slice(10)); else list.push(i);
    ring[random() % ring.length] = new Leaf(i, `r${i}`);
  }
  // Large objects, most of them garbage.
  const keep: number[][] = [];
  for (let i = 0; i < 40; i++) { const a = new Array<number>(20000 + i).fill(i); if (i % 8 === 0) keep.push(a); }
  let total = 0;
  for (const a of keep) total += a[a.length - 1]! + a.length;
  let held = 0;
  for (const [k, v] of map) held += k.length + v.length;
  let inRing = 0;
  for (const l of ring) if (l) inRing += l.n + l.s.length;
  console.log(round, sum(root), total, held, inRing);
}
try {
  const deep = (n: number): number => { if (n === 0) throw new Error("end " + ring.length); return deep(n - 1) + new Leaf(n, "x").n; };
  deep(500);
} catch (e) { console.log((e as Error).message, sum(root)); }
