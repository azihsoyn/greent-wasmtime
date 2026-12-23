class Animal { constructor(name) { this.name = name; } speak() { return `${this.name} makes a sound`; } get upper() { return this.name.toUpperCase(); } }
class Dog extends Animal { constructor(name, breed) { super(name); this.breed = breed; } speak() { return super.speak() + " (woof)"; } }
const list = [new Animal("Cat"), new Dog("Rex", "Lab")];
for (const x of list) console.log(x.speak(), x.upper, x instanceof Dog);
console.log(list);
function counter() { let n = 0; return { next: () => ++n, reset() { n = 0; } }; }
const c = counter(); c.next(); c.next(); console.log(c.next()); c.reset(); console.log(c.next());
const m = new Map(); m.set("a", 1); m.set("b", { c: 2 }); console.log(m, m.get("b").c);
const st = new Set([1, 2, 2]); console.log(st.size, [...st]);
