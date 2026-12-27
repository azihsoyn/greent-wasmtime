for (const x of [null, undefined, 5, "ab", true]) try { console.log(Object.keys(x), Object.values(x), Object.entries(x)); } catch (e) { console.log(e.name, e.message); }
