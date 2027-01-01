module.exports = glob
var globSync = require('./sync.js')
function glob(p, cb) { return new Glob(p, cb) }
glob.sync = globSync
var GlobSync = glob.GlobSync = globSync.GlobSync
glob.glob = glob
glob.Glob = Glob
function Glob(p, cb) { if (!(this instanceof Glob)) return new Glob(p, cb); this.p = p; cb(null, [p]) }
Glob.prototype.go = function () { return this.p + "!" }
