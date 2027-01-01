// `hasOwnProperty` of a class.
class M { static h = { m: 1 }; static on(k) { return this; } } class U extends M {} console.log(U.h === M.h, U.hasOwnProperty("on"), Object.hasOwn(M, "h"));
