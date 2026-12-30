const t = (f) => { try { console.log("no error", f()); } catch (e) { console.log(e.name); } }; const f = ({}) => 1; t(() => f(null)); t(() => f()); t(() => f(3));
