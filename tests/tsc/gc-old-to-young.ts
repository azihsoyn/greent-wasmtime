import { go } from "greent:threads";
class Node { key: number; left: Node | null = null; right: Node | null = null; tag: string; constructor(k: number, t: string) { this.key = k; this.tag = t; } }
class Box { items: Node[] = []; root: Node | null = null; map: Map<number, Node> = new Map(); }
function insert(b: Box, k: number): void {
  const n = new Node(k, "k" + k);
  if (b.root === null) { b.root = n; return; }
  let at = b.root;
  for (;;) {
    if (k === at.key) return;
    if (k < at.key) { if (at.left === null) { at.left = n; return; } at = at.left; }
    else { if (at.right === null) { at.right = n; return; } at = at.right; }
  }
}
function sum(n: Node | null): number { return n === null ? 0 : (n.tag === "k" + n.key ? n.key : 1e12) + sum(n.left) + sum(n.right); }
function work(seed: number, rounds: number): string {
  const b = new Box(); let x = seed, expect = 0; const seen = new Set<number>();
  for (let i = 0; i < rounds; i++) {
    x = (x * 1103 + 12345) % 1000003;
    if (!seen.has(x)) { seen.add(x); expect += x; }
    insert(b, x);
    if (i % 3 === 0) b.items.push(new Node(i, "k" + i));
    if (i % 7 === 0 && b.items.length > 5) b.items[(x % b.items.length)] = new Node(x, "k" + x);
    b.map.set(x % 5000, new Node(x, "k" + x));
  }
  let bad = 0; for (const n of b.items) if (n.tag !== "k" + n.key) bad++;
  b.map.forEach((n, k) => { if (n.key % 5000 !== k || n.tag !== "k" + n.key) bad++; });
  return `${sum(b.root) === expect} ${bad} ${b.items.length} ${b.map.size}`;
}
const r = await Promise.all([1, 2, 3, 4, 5, 6].map((s) => go(() => work(s, 60000))));
console.log(work(7, 60000), r.join(" | "));
