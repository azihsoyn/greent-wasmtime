exports.one = () => 1;
exports.go = () => module.exports.one() + exports.one();
