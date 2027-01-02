const add = new Function("a", "b", "return a + b"); console.log(add(1, 2), add.length, add.name);
const o = { k: 3, f: Function("return this.k") }; console.log(o.f());
const t = "with"; try { Function("x", "return " + "x *")(1); } catch (e) { console.log(e.name, e.message); }
console.log(new Function("a, b", "c", "return [a, b, c].join()")(1, 2, 3));
