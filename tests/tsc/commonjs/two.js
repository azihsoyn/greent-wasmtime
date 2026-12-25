exports.a = 1;
exports.f = function (x) { return x + exports.a; };
module.exports.g = x => x * 3;
