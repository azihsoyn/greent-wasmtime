function f(x) { let n = 0; try { return (n++, x) instanceof Nowhere; } catch (e) { return n + ":" + e.message; } finally { console.log("done", n); } } console.log(f([1]));
