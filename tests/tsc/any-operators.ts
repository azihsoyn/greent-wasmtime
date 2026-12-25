// Operators on an `any`.
function v(s: string): any { return JSON.parse(s); }
const five = v("5"), s = v('"7"'), t = v("true"), nul = v("null"), arr = v("[1,2]"), obj = v('{"a":1}'), e = v("[]");
console.log(five - 1, five * five, -five, five / 2, five % 2, five ** 2, five + 1, 1 + five, five + s, s + 1, t + 1, nul + 1, arr + 1, obj + "x", +s, -s, s * 2, ~five);
console.log(five < 6, five > s, s < "8", s < v('"10"'), five <= 5, 5 >= five, nul < 1, obj < 1, arr < arr);
console.log(five | 1, 1 | five, five << 2, five >>> 1, five & s, s ^ 1);
console.log(five == 5, five == "5", s == 7, t == 1, nul == undefined, nul == 0, arr == "1,2", obj == obj, obj == arr, five != 5, e == "", e == 0);
let n = 0, x: any = v("1"); n += five; n -= s; n += v("2") * 3; x += 1; x++; console.log(n, x, x++, ++x, x--, x); x += "a"; console.log(x); let q: any = v('"5"'); q++; console.log(q);
const o: any = v('{"count":1,"list":[1,2,3]}'); let sum = 0; for (const y of o.list) sum += y; console.log(sum, o.count + 1);
const u: number | string = v("1") == 1 ? 5 : "a"; const w: number | string = JSON.parse("5"); console.log(u == w, w == "5", w != 5);
const d: any = new Date(1000); console.log(d - 1, d > 5, d - d, `${five + 1}`, Math.max(five, 3), five + 1 === 6 ? "yes" : "no");
