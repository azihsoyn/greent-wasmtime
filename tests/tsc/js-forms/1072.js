console.log("a1b2".replace(/([a-z])(\d)/g, (m, ...r) => r.length + r[0])); console.log("aXbX".replace("X", (...a) => a.join("|")), "aXbX".replaceAll("X", (...a) => a[1]));
