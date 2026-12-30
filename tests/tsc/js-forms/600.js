"use strict"; [{ a: 1 }].forEach(Object.freeze); const l = [{ a: 1 }].map(Object.freeze); try { l[0].a = 2; } catch (e) { console.log(e.message); } console.log(l, Object.isFrozen(l[0]));
