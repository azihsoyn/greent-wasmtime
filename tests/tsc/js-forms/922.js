function get(s) { return s._z; } const t = { get de() { return get(this); } }; const q = { _z: 4 }; Object.defineProperty(q, "de", Object.getOwnPropertyDescriptor(t, "de")); console.log(q.de);
