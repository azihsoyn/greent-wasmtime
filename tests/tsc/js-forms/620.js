"use strict"; const o = { a: 1 }; Reflect.preventExtensions(o); try { o.b = 2; } catch (e) { console.log(e.message); } console.log(o, Reflect.isExtensible(o));
