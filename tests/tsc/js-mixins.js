// Functions that extend the class they are given.
const Flies = (B) => class extends B { fly() { return this.name + " flies"; } };
const Swims = (B) => class Swimmer extends B { swim() { return this.name + " swims"; } };
class Animal { constructor(name) { this.name = name; } }
class Duck extends Flies(Swims(Animal)) { constructor(n) { super(n); this.legs = 2; } }
class Eel extends Swims(Animal) {}
const d = new Duck("duck");
console.log(d.fly(), d.swim(), d, new Eel("eel").swim(), d instanceof Animal, new Eel("e") instanceof Duck);
// Its constructor gives the arguments to the parent.
function Tagged(Base) {
  return class extends Base {
    constructor(...args) { super(...args); this.tags = []; }
    tag(t) { this.tags.push(t); return this; }
  };
}
class Pair { constructor(a, b = 5) { this.a = a; this.b = b; } }
class TaggedPair extends Tagged(Pair) {}
console.log(new TaggedPair(1, 2).tag("x").tag("y"), new TaggedPair("one").b + 1);
// `super.m()`, static members, and a class that is a value.
const Loud = (B) => class extends B { hi() { return super.hi() + "!"; } static make() { return new this(); } };
class Quiet { hi() { return "hi"; } }
const LoudQuiet = Loud(Quiet);
console.log(new LoudQuiet().hi(), LoudQuiet.make().hi());
const Named = (B) => { class X extends B { x() { return X.name; } } return X; };
console.log(new (Named(Quiet))().x(), new (Named(class { q() { return 1; } }))().q());
// One that uses another, fields and getters, and `Object`.
const Json = (B) => class extends B { json() { return JSON.stringify(this); } };
const Equal = (B) => class extends Json(B) { eq(o) { return this.json() === o.json(); } };
class Point { constructor(x) { this.x = x; } }
class P extends Equal(Point) {}
console.log(new P(1).eq(new P(1)), new P(1).eq(new P(2)));
const Counts = (B) => class extends B { count = 0; inc() { this.count++; return this; } get twice() { return this.count * 2; } };
class C extends Counts(Object) {}
console.log(new C().inc().inc().twice);
// Arrays spread into fixed parameters.
const xs = [1, 2];
class G { add(a, b, c) { return a + "," + b + "," + c; } }
console.log(new G().add(...xs), new G().add(0, ...xs), new G().add(...xs, ...xs));
