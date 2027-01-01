// A class cannot be used before its declaration.
try { new K(); } catch (e) { console.log(e.name, e.message); }
class K { constructor() { this.a = 1; } }
console.log(new K());
