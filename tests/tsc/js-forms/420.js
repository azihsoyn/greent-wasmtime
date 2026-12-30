const e = new Error("a"); const k = "code"; e[k] = "E1"; console.log(e.code, e[k], Object.keys(e), "code" in e, JSON.stringify(e)); for (const x in e) console.log(x);
