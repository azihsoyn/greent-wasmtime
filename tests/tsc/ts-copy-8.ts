function greet(this: { name: string }, hi: string, end = "!") { return `${hi} ${this.name}${end}`; }
console.log(greet.call({ name: "a" }, "yo"), greet.apply({ name: "b" }, ["hey", "?"])); const g = greet.bind({ name: "c" }); console.log(g("hi"));
