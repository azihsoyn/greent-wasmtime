const { stringify, isRawJSON } = JSON; console.log(stringify({ a: 1 }), typeof isRawJSON); function f() { const { parse: p, nope } = JSON; return [p("[1]"), nope]; } console.log(f());
