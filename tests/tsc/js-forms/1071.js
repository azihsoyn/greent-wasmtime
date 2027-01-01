console.log("a1b2".replace(/([a-z])(\d)/g, (...a) => a.length + a[1] + a[2] + a[3])); console.log("a1".replace(/(\d)/, function () { return "<" + arguments[1] + arguments.length + ">"; }));
