const same = (s, ...v) => String.raw(s, ...v);
console.log(same`\u0041${1}\n${2}`, String.raw({ raw: ["x", "y", "z"] }, 0, 1, 2), String.raw({ raw: "abc" }, "-", "+"));
const t = (s) => s.raw[0] + s[0]; console.log(t`\t|`);
