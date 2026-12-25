// greent-tsc has no eval, so `greent fallback.js 4` needs GREENT_QUICKJS.
const n = Number(scriptArgs[1]);
console.log("fallback", eval("n + 1"));
