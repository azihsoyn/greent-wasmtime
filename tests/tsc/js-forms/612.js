const list = [() => v1, () => v2]; list.forEach((f) => { try { f(); } catch (e) { console.log(e.message); } }); const v1 = 1, v2 = 2; console.log(list.map((f) => f()));
