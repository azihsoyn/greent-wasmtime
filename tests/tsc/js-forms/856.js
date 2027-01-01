function mk(pm) { const u = () => _; const seen = pm && new Set(); function init(i) { if (seen) i.x = 1; } function _(d) { init(d); return d; } return u; } console.log(mk({})()({}));
