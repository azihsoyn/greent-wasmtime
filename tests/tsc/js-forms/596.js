"use strict"; const f = Object.freeze(() => 1); try { f.x = 1; } catch (x) { console.log(x.message); } console.log(f(), Object.isFrozen(f));
