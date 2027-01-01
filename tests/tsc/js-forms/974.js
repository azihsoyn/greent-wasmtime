function* G(s) { yield s; } (function (G) { G.x = 1; })(G || (G = {})); console.log(G.x, [...G(3)]);
