var isDom = function (o) { return o != null && o instanceof HTMLElement; }; console.log(isDom(null)); try { isDom({ a: 1 }); } catch (e) { console.log(e instanceof ReferenceError, String(e)); }
