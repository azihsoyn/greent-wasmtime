const f = (x) => new Set(x); try { f(5); } catch (e) { console.log(e.name, e.message); } try { f({}); } catch (e) { console.log(e.name); }
