// The size of a `Map`, asked by a class that extends it.
class M extends Map { get size() { return super.size + 1; } } const m = new M(); m.set("a", 1); console.log(m.size);
