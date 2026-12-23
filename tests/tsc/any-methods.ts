// Methods of arrays, strings and numbers that are `any`.
const a: any = [3, 1, 2];
console.log(a.map((x: any) => x * 2), a.filter((x) => x > 1), a.length);
a.push(9);
console.log(a.join("-"), a.indexOf(9), a.includes(4), a.slice(1, 3));
a.sort((x: any, y: any) => x - y);
console.log(a, a.reduce((s: any, x: any) => s + x, 0), a.pop(), a);
a.forEach((x: any, i: any) => console.log(i, x));
console.log(a.find((x: any) => x > 1), a.some((x: any) => x > 100), a.every((x: any) => x > 0));
const b: any = JSON.parse('[1,"x",{"k":[1,2]}]');
b.push({ z: 1 });
b[0] = "first";
b[2].k.push(3);
console.log(JSON.stringify(b), b.concat([5]).length, b.reverse().length);
{
const s: any = "Hello, World";
console.log(s.toUpperCase(), s.slice(0, 5), s.split(", "), s.indexOf("W"), s.charAt(1), s.length);
console.log(s.replace("World", "you"), s.replace(/o/g, "0"), s.padStart(15, "*"), s.at(-1), s.startsWith("He"));
const n: any = 3.14159;
console.log(n.toFixed(2), n.toString(), (255 as any).toString(16));
console.log(s.replace(/[A-Z]/g, (m: any) => m + m));
}
{
const a: any = [3, 1, 2];
console.log(a.filter((x) => x > 1));
}
// `replace` with a function in a variable.
function r(s: string, by: unknown): string { const g = (m: string): string => m + String(by); return s.replace(/a/g, g); }
console.log(r("banana", 1));
