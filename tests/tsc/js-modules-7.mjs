{ async function f() { await null; return w; } const p = f(); const w = 5; p.then((v) => console.log(v)); const q = (async () => r)(); q.catch((e) => console.log(e.message)); const r = 1; }
