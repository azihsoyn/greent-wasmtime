const l = [() => 1, () => 2]; l.forEach((f) => { f.tag = 1; }); console.log(l[0].tag, l.map((f) => f.tag));
