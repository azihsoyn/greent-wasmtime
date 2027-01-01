var g = Object.getOwnPropertyDescriptor; if (g) { try { g([], "length"); } catch (e) { g = null; } } console.log(g({ a: 1 }, "a"));
