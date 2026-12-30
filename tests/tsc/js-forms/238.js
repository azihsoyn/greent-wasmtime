const r = /a/g; console.log(r instanceof RegExp && r[Symbol.matchAll] === RegExp.prototype[Symbol.matchAll], r[Symbol.replace] === RegExp.prototype[Symbol.replace], typeof r[Symbol.match]);
