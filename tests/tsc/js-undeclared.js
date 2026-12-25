// Names that nothing declares.
(function () { console.log(typeof nope, typeof window === "undefined", typeof process !== "undefined"); })();
(function () { try { nope; } catch (e) { console.log(e.name, e.message, e instanceof ReferenceError); } })();
(function () { try { nope(1); } catch (e) { console.log(e.name, e.message); } })();
(function () { try { nope.x.y = 1; } catch (e) { console.log(e.name, e.message); } })();
(function () { const f = () => nope + 1; try { f(); } catch (e) { console.log(e.name); } })();
(function () { if (typeof document !== "undefined") { document.title = "x"; document.body.append(1); } console.log("ok"); })();
(function () { try { new Nope(); } catch (e) { console.log(e.name, e.message); } })();
(function () { const h = (x) => { try { return x ? 1 : nope; } catch { return "no"; } }; console.log(h(1), h(0)); })();
(function () { try { throw new ReferenceError("r"); } catch (e) { console.log(String(e)); } })();
(function () { console.log(globalThis.missing, globalThis.missing === undefined, globalThis.parseInt("7")); try { globalThis.missing(); } catch (e) { console.log(e.name); } try { globalThis.missing.x; } catch (e) { console.log(e.name); } })();
(function () { const f = () => { const r = later + 1; return r; }; const later = 2; console.log(f()); function g() { return typeof v + v; var v = 1; } console.log(g()); for (const [a, { b = 1 }] of [[1, {}]]) console.log(a, b); })();
(function () { const o = { nope: 1, m() { return this.nope; } }; const { nope: z } = o; console.log(o.m(), z); try { ({ nope }); } catch (e) { console.log(e.message); } try { `${nope}`; } catch (e) { console.log(e.message); } try { [...nope]; } catch (e) { console.log(e.message); } })();
