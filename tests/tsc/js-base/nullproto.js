class A {} new A(); const n = Object.create(null); n.a = 1; const m = Object.create(n); console.log(m.a, m.toString, m.constructor, "hasOwnProperty" in m, Object.keys(m), n);
