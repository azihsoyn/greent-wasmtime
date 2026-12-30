var s = Symbol("q"); try { console.log(`${s}`); } catch (e) { console.log(e.name, e.message); }
