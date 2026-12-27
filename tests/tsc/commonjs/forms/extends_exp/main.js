const {Base}=require("./a");
class C extends Base { hi() { return "C" + super.hi(); } } console.log(new C().hi());
const E = require("./e");
class F extends E.Err {} try { throw new F("m"); } catch (e) { console.log(e instanceof E.Err, e.message); }
