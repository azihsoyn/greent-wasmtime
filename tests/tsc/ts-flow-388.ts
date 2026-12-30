// BigInts in values of unknown type are primitive values, and the `valueOf` of
// an object can give one.
const values: unknown[] = [10n, 3n, 2, "4", { valueOf: () => 5n }];
const add = (a: any, b: any): any => a + b;
const less = (a: any, b: any): boolean => a < b;
console.log(add(values[0], values[1]), add(values[0], values[3]), add(values[4], 1n));
console.log(less(values[0], values[1]), less(values[1], values[3]), less(values[2], values[0]));
try {
  console.log(add(values[0], values[2]));
} catch (e) {
  console.log((e as Error).name);
}
console.log((values[0] as any) == 10, (values[0] as any) === 10n, typeof (values[4] as any).valueOf());
const sum = (xs: any[]) => xs.reduce((a, b) => a * b);
console.log(sum([2n, 3n, 4n]), `${values[0]}`, String(values[1]) + "x");
