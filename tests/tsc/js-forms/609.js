const t = () => typeof u; try { t(); } catch (e) { console.log(e.message); } const u = 1; console.log(t(), typeof nothing);
