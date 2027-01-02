(function () {
  var events = require("events"), hasProp = {}.hasOwnProperty, bind = function (fn, me) { return function () { return fn.apply(me, arguments); }; },
    extend = function (child, parent) { for (var key in parent) { if (hasProp.call(parent, key)) child[key] = parent[key]; } function ctor() { this.constructor = child; } ctor.prototype = parent.prototype; child.prototype = new ctor(); child.__super__ = parent.prototype; return child; };
  exports.Parser = (function (superClass) {
    extend(Parser, superClass);
    function Parser() { this.reset = bind(this.reset, this); this.reset(); }
    Parser.prototype.reset = function () { this.removeAllListeners(); this.on("end", (x) => console.log("end", x)); return this.emit("end", 5); };
    return Parser;
  })(events);
}).call(this);
const p = new exports.Parser(); console.log(p.reset(), p instanceof exports.Parser, p instanceof require("events").EventEmitter, p.listenerCount("end"));
