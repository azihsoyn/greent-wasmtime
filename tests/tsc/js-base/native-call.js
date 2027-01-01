class M extends Map { set(k, v) { return Map.prototype.set.call(this, k, v + 1); } } const m = new M(); m.set(1, 2); console.log(m.get(1));
