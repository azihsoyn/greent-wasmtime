// Namespaces of TypeScript, `new.target`, and a package's file for browsers.
const util_1 = require("./util");
console.log(util_1.kinds, util_1.util.join(["a", 1]), util_1.util.same(2), util_1.objects.merge({ a: 1 }, { b: 2 }));
console.log(require("callers")());

class Issue extends Error {
  constructor(issues) {
    super();
    const proto = new.target.prototype;
    if (Object.setPrototypeOf) {
      Object.setPrototypeOf(this, proto);
    } else {
      this.__proto__ = proto;
    }
    this.name = "Issue";
    this.issues = issues;
  }
  get message() { return JSON.stringify(this.issues); }
}
class More extends Issue {}
const e = new More([1, 2]);
console.log(e.name, e.message, e instanceof More, e instanceof Issue, e instanceof Error);

function Point(x) {
  if (!new.target) return new Point(x);
  this.x = x;
}
console.log(Point(1).x, new Point(2).x, Point(3) instanceof Point);
