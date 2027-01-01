// What one built-in object cannot get yet is an error, not ignored.
const t = (f) => { try { return f() === "own" ? "own" : "ignored"; } catch (e) { return e instanceof TypeError && /cannot be replaced yet/.test(e.message) ? "own" : e.message; } };
console.log(t(() => { const m = new Map(); m.get = () => "own"; return m.get(1); }), t(() => { const m = new Set(); m.add = () => "own"; return m.add(1); }), t(() => { const m = /a/; m.test = () => "own"; return m.test(1); }));
console.log(t(() => { const m = [1]; m.push = () => "own"; return m.push(1); }), t(() => { const m = Promise.resolve(1); m.then = () => "own"; return m.then(1); }));
const o = { get: 1, push: 2 }; o.get = () => "g"; o.push = () => "p"; function F() {} F.get = () => "F"; F.push = () => "P"; console.log(o.get() + o.push() + F.get() + F.push());
const m = new Map(); m.foo = 1; console.log(m.foo);
try { const q = new Date(1); q.valueOf = () => 42; console.log(q - 1 === 41); } catch (e) { console.log(/cannot be replaced yet/.test(e.message)); }
