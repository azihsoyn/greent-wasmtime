function id(x) { return x; } const p = { get a() { return id(this) === e; }, set a(v) { id(this).z = v; } }; const e = Object.create(p); console.log(e.a, p.a); e.a = 5; console.log(e.z, p.z);
