const t = (f) => { try { console.log("no error", f()); } catch (e) { console.log(e.name); } }; const f = ({ ...r }) => r; t(() => f(null)); t(() => f({ a: 1 }));
