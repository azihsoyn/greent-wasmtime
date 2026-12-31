// Written for ES5, with getters given to the prototype, and exported.
var Parser = function Parser(options, input) { this.options = options; this.input = input; this.pos = 0; };
var accessors = { left: { configurable: true }, done: { configurable: true } };
accessors.left.get = function () { return this.input.length - this.pos; };
accessors.done.get = function () { return this.left === 0; };
Parser.prototype.next = function () { return this.input[this.pos++]; };
Parser.prototype.parse = function () { const out = []; while (!this.done) out.push(this.next()); return out; };
Parser.extend = function () { var plugins = [], len = arguments.length; while (len--) plugins[len] = arguments[len]; var cls = this; for (var i = 0; i < plugins.length; i++) cls = plugins[i](cls); return cls; };
Parser.parse = function (input, options) { return new this(options, input).parse(); };
Object.defineProperties(Parser.prototype, accessors);
export { Parser };
export class Plain { constructor(options, input) { this.input = input; } parse() { return [this.input]; } }
