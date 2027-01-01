class A { then(f, r) { r(new Error("no")); } } (async () => { try { await new A(); } catch (e) { console.log(e.message); } Promise.all([new A()]).catch((e) => console.log("all", e.message)); })();
