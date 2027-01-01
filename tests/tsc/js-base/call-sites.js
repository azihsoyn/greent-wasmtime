// The text of a call that a getter comes before.
class Z { get c() { return [1].map((x) => x).length; } }
const made = (k) => { class Z { get d() { return k; } } return new Z(); };
try { ((z) => z.c())(new Z()); } catch (e) { console.log(e.message); }
try { ((z) => z.d())(made(1)); } catch (e) { console.log(e.message); }
