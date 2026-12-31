module.exports = globSync
globSync.GlobSync = GlobSync
var Glob = require('./glob.js').Glob
function globSync(p) { return new GlobSync(p).found }
function GlobSync(p) { this.found = [p, typeof Glob] }
