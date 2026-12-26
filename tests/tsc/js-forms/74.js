function up(o) { let n = 0; while (o) { n++; o = Object.getPrototypeOf(o); } return n; } console.log(up({}), up(Object.create({})), up(null));
