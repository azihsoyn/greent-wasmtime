var dd = require("domain"); function go(fn) { var d = dd.create(); d.once("error", console.log); var b = d.bind(fn); d.exit(); return b(4); } console.log(go((x) => x + 1));
