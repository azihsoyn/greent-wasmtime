const x = 5; try { x(); } catch (e) { console.log(e instanceof TypeError, e.message); } const s = "q"; try { s.t(); } catch (e) { console.log(e.message); }
