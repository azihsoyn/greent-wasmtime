const a = [1, 2, 3]; delete a[1]; console.log(a, 1 in a, a.length); for (const k in a) console.log(k); for (const v of a) console.log(v);
