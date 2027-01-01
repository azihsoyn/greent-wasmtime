const p = require("perf_hooks"); const o = { p }; console.log(typeof o.p.performance.now(), typeof o.p.PerformanceEntry);
