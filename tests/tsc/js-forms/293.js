const f = (o, k) => k in o; for (const x of [5, "a", undefined, null, true]) try { console.log(f(x, "b")); } catch (e) { console.log(e.name, e.message); }
