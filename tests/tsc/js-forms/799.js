var has = function (o, p) { return Object.prototype.hasOwnProperty.call(o, p); }; function t(s) { return has(s, "raw") && has(s, "length"); } console.log(t`a`, t([1]), t({}));
