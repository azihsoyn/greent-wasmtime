// The names of classes in the message about a cycle.
class N1 { constructor() { this.kids = []; } } const n = new N1(), m = new N1(); n.kids.push(1, m); m.kids.push(n); try { JSON.stringify(n); } catch (e) { console.log(e.message); }
const k = [N1]; class N2 extends N1 {} const q = new N2(); q.a = q; try { JSON.stringify(q); } catch (e) { console.log(e.message); }
