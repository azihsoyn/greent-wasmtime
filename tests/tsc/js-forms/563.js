var s = Symbol("q"); try { console.log(["a", s] + ""); } catch (e) { console.log(e.name, e.message); }
