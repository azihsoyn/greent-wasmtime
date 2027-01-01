exports.Map = function Map(a) { this.a = a; }; exports.Map.prototype.get = function get() { return this.a; }; console.log(new exports.Map(4), new Map([[1, 2]]).get(1), exports.Map.name);
