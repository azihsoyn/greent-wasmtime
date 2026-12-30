var s = Symbol("q"); try { console.log([s].join()); } catch (e) { console.log(e.name, e.message); }
