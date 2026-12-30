"use strict"; const xs = [{ a: 1 }, { a: 2 }].map(Object.freeze); try { xs[0].a = 2; } catch (e) { console.log(e.message); } console.log(xs);
