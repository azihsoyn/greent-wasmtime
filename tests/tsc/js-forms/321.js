const t = (f) => { try { console.log("no error", f()); } catch (e) { console.log(e.name); } }; const f = (v) => { const {} = v; return 1; }; t(() => f(null)); t(() => f({}));
