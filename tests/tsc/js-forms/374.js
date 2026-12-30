const q = (fn) => { try { return fn(); } catch (e) { return e.message; } }; console.log(q(5), q("a"), q(undefined), q({}));
