// Each call makes a class, whose prototype gets members when the first
// instance is made.
const own = new WeakSet([Object.prototype, Error.prototype]);
function lazily(proto, key, make) {
  Object.defineProperty(proto, key, {
    configurable: true,
    get() { const value = make(this); Object.defineProperty(this, key, { value, configurable: true, writable: true }); return value; },
    set(value) { Object.defineProperty(this, key, { value, configurable: true, writable: true }); },
  });
}
export function make(name, Parent, more) {
  class Definition extends (Parent ?? Object) {}
  Object.defineProperty(Definition, "name", { value: name });
  function made(issues) {
    const self = Parent ? new Definition() : this;
    self.issues = issues;
    Object.defineProperty(self, "message", { get() { return JSON.stringify(this.issues); }, enumerable: true, configurable: true });
    const proto = Object.getPrototypeOf(self);
    if (!own.has(proto)) { own.add(proto); for (const k in more) lazily(proto, k, more[k]); }
    return self;
  }
  Object.defineProperty(made, "name", { value: name });
  return made;
}
