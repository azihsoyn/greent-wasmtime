"use strict"; const f = Object.freeze; const o = f([1]); try { o.push(2); } catch (e) { console.log(e.message); } console.log(o);
