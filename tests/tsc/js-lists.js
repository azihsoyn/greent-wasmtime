class Node1 { constructor(v) { this.v = v; this.next = null; } }
class List { constructor() { this.head = null; this.size = 0; } push(v) { const n = new Node1(v); if (!this.head) this.head = n; else { let c = this.head; while (c.next) c = c.next; c.next = n; } this.size++; return this; }
  sum() { let s = 0; for (let c = this.head; c !== null; c = c.next) s += c.v; return s; } reverse() { let p = null, c = this.head; while (c) { const n = c.next; c.next = p; p = c; c = n; } this.head = p; } }
const l = new List(); l.push(1).push(2).push(3); console.log(l.sum(), l.size); l.reverse(); console.log(l.head.v, l.head.next.v);
class Tree { constructor(k) { this.k = k; this.l = null; this.r = null; } add(k) { if (k < this.k) { if (this.l) this.l.add(k); else this.l = new Tree(k); } else if (this.r) this.r.add(k); else this.r = new Tree(k); }
  walk(f) { if (this.l) this.l.walk(f); f(this.k); if (this.r) this.r.walk(f); } depth() { return 1 + Math.max(this.l ? this.l.depth() : 0, this.r ? this.r.depth() : 0); } }
const t = new Tree(5); [3, 8, 1, 4, 9, 7].forEach((k) => t.add(k)); const out = []; t.walk((k) => out.push(k)); console.log(out.join(), t.depth());
try { l.head.next.next.next.v; } catch (e) { console.log(e instanceof TypeError, e.message); }
try { l.head.next.next.next.v = 1; } catch (e) { console.log(e instanceof TypeError, e.message); }
try { new List().head.push(1); } catch (e) { console.log(e instanceof TypeError); }
