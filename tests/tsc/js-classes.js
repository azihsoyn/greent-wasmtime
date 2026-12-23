class Node2 { constructor(value) { this.value = value; this.left = null; this.right = null; } }
class Tree {
  constructor() { this.root = null; this.size = 0; }
  insert(v) {
    const n = new Node2(v); this.size++;
    if (!this.root) { this.root = n; return this; }
    let at = this.root;
    while (true) {
      if (v < at.value) { if (!at.left) { at.left = n; return this; } at = at.left; }
      else { if (!at.right) { at.right = n; return this; } at = at.right; }
    }
  }
  *walk(n = this.root) { if (n) { yield* this.walk(n.left); yield n.value; yield* this.walk(n.right); } }
  toArray() { const out = []; const go = (n) => { if (n) { go(n.left); out.push(n.value); go(n.right); } }; go(this.root); return out; }
}
const t = new Tree(); for (const v of [5, 2, 8, 1, 9, 3]) t.insert(v);
console.log(t.toArray(), t.size);
