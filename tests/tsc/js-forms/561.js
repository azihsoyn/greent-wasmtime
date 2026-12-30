var s = Symbol("q"); try { console.log(s + 1); } catch (e) { console.log(e.name, e.message); }
