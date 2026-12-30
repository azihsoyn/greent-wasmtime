var t = []; try { fs[0]; } catch (e) { t.push(e.message); } { let q = () => z; try { q(); } catch (e) { t.push(e.name + e.message); } let z = 1; t.push(q()); } console.log(t);
