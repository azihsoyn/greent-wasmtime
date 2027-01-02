function cwd(t) { const b = t && false; if (b === false) { try { return b.startsWith("x"); } catch (e) { return e.constructor.name; } } return "x"; } console.log(cwd(1));
