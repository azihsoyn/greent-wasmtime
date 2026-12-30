function deep(n) { return n === 0 ? t : deep(n - 1); } try { deep(3); } catch (e) { console.log(e.message); } const t = "t"; console.log(deep(2));
