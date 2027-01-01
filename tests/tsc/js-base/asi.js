class A { constructor(o) { this.o = o } static of(x) { return new this(x) } m() { return 1 } }
class B extends A {
  constructor(opt) {
    opt = opt || {}
    super(opt)
    this.z = []
    super.m()
    this.q = 4
    if (opt.x) super.m()
  }
}
const b = new B()
b.toString
const c = b
new B({ x: 1 }).constructor
const d = [c]
class C extends B { #p = 1
  #n() { return this.#p }
  go() {
    let x = this.#p
    this.#n()
    return x
  }
}
console.log(b, d.length, new C().go())
