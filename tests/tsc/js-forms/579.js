function on(g) { try { g(); } catch (e) { console.log(e.message); } return () => 7; } const stop = on(() => stop()); console.log(stop());
