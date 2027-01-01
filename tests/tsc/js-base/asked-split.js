class A { [Symbol.split](s) { return [s, "!"]; } } console.log("ab".split(new A()));
