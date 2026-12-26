// What `$` stands for in the text that replaces a match.
const s = "John Smith, Jane Doe";
for (const by of ["$2 $1", "$$", "$&!", "[$`]", "[$']", "$", "a$", "$$1", "$0", "$3", "$1$1", "$10", "$01", "$02x", "$12", "$<a>", "$<", "$x$1", "$$$1$$", "", "$&$&", "é$1ü"]) {
  console.log(JSON.stringify(by), s.replace(/(\w+) (\w+)/, by), "|", s.replace(/(\w+) (\w+)/g, by));
}
for (const by of ["$<last> $<first>", "$<none>|", "$<last", "$2$<first>", "$<>", "$<first>$<first>"]) console.log(JSON.stringify(by), s.replace(/(?<first>\w+) (?<last>\w+)/g, by));
console.log("abcabc".replace(/(a)|(b)|(c)/g, "[$1$2$3]"), "aXbX".replace(/x/gi, "$&$&"), "abc".replace(/(?:)/g, "-$&$'"), "aaa".replaceAll(/a/g, "$'"));
console.log("abcdefghijkl".replace(/(a)(b)(c)(d)(e)(f)(g)(h)(i)(j)(k)(l)/, "$12$11$10$1$13$012"), "ab".replace(/(?<x>a)|(?<y>b)/g, "<$<y>>"));
