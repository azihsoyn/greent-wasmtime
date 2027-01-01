const is = (a, C) => a.constructor === C; console.log(is("a", String), is(1, Number), is(true, Boolean), is([], Array)); const f2 = (T) => new T(3); console.log(f2(Number) + 1);
