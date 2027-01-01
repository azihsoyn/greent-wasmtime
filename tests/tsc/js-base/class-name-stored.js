// A class cannot be given another value in itself.
class A { m() { A = 1; } } try { new A().m(); } catch (e) { console.log(e.message); }
