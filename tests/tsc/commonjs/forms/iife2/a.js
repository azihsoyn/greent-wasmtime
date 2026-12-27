(function () { "use strict"; function lib(x) { return x; } if (typeof module === "object" && module.exports) { module.exports = lib; } else { globalThis.lib = lib; } })();
