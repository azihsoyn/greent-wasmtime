function run(gen) { let value; while (!({ value } = gen.next()).done) { console.log(value); } return value; } console.log(run((function* () { yield 1; yield 2; return 3; })()));
