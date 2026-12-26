// Typed: the positions of groups, with the flag `d`.
const m: RegExpExecArray | null = /(?<key>\w+)=(?<value>\d+)?/d.exec("  size=42;");
if (m !== null && m.indices !== undefined) {
  const [from, to] = m.indices[0];
  console.log(from, to, m.indices[1][0], m.indices.length);
  if (m.indices.groups !== undefined) console.log(m.indices.groups.value);
}
const plain = /a/.exec("a");
console.log(plain !== null && plain.indices === undefined);
