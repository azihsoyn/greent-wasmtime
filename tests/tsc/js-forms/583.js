(function () { const r = []; const run = () => { try { r.push(v); } catch (e) { r.push(e.message); } }; run(); let v = 5; run(); v = 6; run(); console.log(r); })();
