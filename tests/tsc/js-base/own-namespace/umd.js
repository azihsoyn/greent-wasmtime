(function (root, factory) {
    if (typeof define === 'function' && define.amd) { define([], function () { return factory(); }); }
    else if (typeof module === 'object' && module.exports) { module.exports = factory(); }
    else { root.jsonSchema = factory(); }
}(this, function () {
var exports = validate
exports.Integer = {type:"integer"};
exports.validate = validate;
function validate(a, b) { return validate._validate(a, b); }
validate._validate = function (a, b) { return a + b; };
return exports;
}));
