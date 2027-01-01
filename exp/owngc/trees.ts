class Node { l: Node | null; r: Node | null; constructor(l: Node | null, r: Node | null) { this.l = l; this.r = r; } }
function make(d: number): Node { return d === 0 ? new Node(null, null) : new Node(make(d - 1), make(d - 1)); }
function check(n: Node): number { return n.l === null ? 1 : 1 + check(n.l) + check(n.r!); }
const max = 18;
const long = make(max);
for (let d = 4; d <= max; d += 4) {
  const n = 1 << (max - d + 4);
  let c = 0;
  for (let i = 0; i < n; i++) c += check(make(d));
  console.log(n, d, c);
}
console.log(check(long));
